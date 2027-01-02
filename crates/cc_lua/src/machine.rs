//! Luau, and the rules under which a script runs in it.

use std::cell::{Cell, RefCell};
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::ptr;
use std::rc::Rc;
use std::time::Instant;

use mlua::ffi::{self, lua_State};
use mlua::{ChunkMode, Compiler, Lua, LuaOptions, StdLib};

use crate::wire::{In, Next, Out};
use crate::{Failure, Game, Job, LuaState, MOST_HANDED_OVER, MOST_MEMORY, MOST_TIME};

/// How deep tables go that are handed to the game: waypoints, a list of
/// `{x, y}`, are the deepest the functions take.
const ARGUMENT_DEPTH: u32 = 2;
/// How deep the table goes that a chunk returns.
const RESULT_DEPTH: u32 = 32;

/// The script that is running on this thread.
struct Run<'a, 'g> {
    game: &'a mut Game<'g>,
    arguments: Out,
    results: Out,
    handed_over: usize,
    instructions: u32,
    allowed: u32,
    begun: Instant,
    took_too_long: bool,
}

thread_local! {
    static RUNNING: Cell<*mut c_void> = const { Cell::new(ptr::null_mut()) };
}

/// Gives the place back to the script before, also after a panic.
struct Turn(*mut c_void);

impl Drop for Turn {
    fn drop(&mut self) {
        RUNNING.set(self.0);
    }
}

pub fn state() -> LuaState {
    LuaState::Ready
}

pub fn load() {}

/// Run a script to its end. Returns what the chunk returned, as one value in
/// [`crate::wire`] bytes.
pub fn run(job: &Job, game: &mut Game) -> Result<Out, Failure> {
    let mut run = Run {
        game,
        arguments: Out::default(),
        results: Out::default(),
        handed_over: 0,
        instructions: 0,
        allowed: job.instructions,
        begun: Instant::now(),
        took_too_long: false,
    };
    let result = {
        let _turn = Turn(RUNNING.replace((&raw mut run).cast()));
        run_in_luau(job)
    };
    result.map_err(|e| {
        let text = match &e {
            // What mlua has to say about this one is "<nil>".
            mlua::Error::MemoryError(_) => "memory error: Script took too much memory".into(),
            e => e.to_string(),
        };
        if run.took_too_long { Failure::TookTooLong(text) } else { Failure::Error(text) }
    })
}

impl Run<'_, '_> {
    /// Whether the script has held everything up for too long. Once it has,
    /// it stays so.
    fn is_late(&mut self) -> bool {
        self.took_too_long |= self.begun.elapsed() > MOST_TIME;
        self.took_too_long
    }
}

fn run_in_luau(job: &Job) -> mlua::Result<Out> {
    // Lua keeps the pointers, for its traces.
    let names: Vec<CString> = job
        .functions
        .iter()
        .map(|f| CString::new(f.rsplit('.').next().unwrap_or(f)))
        .collect::<Result<_, _>>()
        .map_err(mlua::Error::external)?;

    // Nothing that reaches outside: no `os`, no `debug`, and no `package`, whose `require` reads files.
    let libraries = StdLib::COROUTINE
        | StdLib::TABLE
        | StdLib::STRING
        | StdLib::UTF8
        | StdLib::BIT
        | StdLib::BUFFER
        | StdLib::VECTOR
        | StdLib::MATH;
    let lua = Lua::new_with(libraries, LuaOptions::default())?;
    lua.set_memory_limit(MOST_MEMORY)?;
    // SAFETY: the closures keep the stack rules of Lua's C interface, and what they can throw is caught by
    // `exec_raw`.
    unsafe {
        lua.exec_raw::<()>((), |state| {
            put_ctx(state, job.functions, &names);
            put_guards(state);
            (*ffi::lua_callbacks(state)).interrupt = Some(interrupt);
        })?;
    }
    lua.sandbox(true)?;

    let name = format!("={}", job.name);
    let value: mlua::Value = match compiled(job.source) {
        Some(bytecode) => lua.load(&*bytecode).set_name(name).set_mode(ChunkMode::Binary).call(())?,
        // For what is wrong with it. Never as bytecode: Luau trusts that, so a script could do anything.
        None => lua.load(job.source).set_name(name).set_mode(ChunkMode::Text).eval()?,
    };

    let mut returned = Out::default();
    let mut fits = false;
    unsafe { lua.exec_raw::<()>(value, |state| fits = write(state, 1, &mut returned, RESULT_DEPTH, MOST_HANDED_OVER))? };
    fits.then_some(returned).ok_or_else(|| mlua::Error::runtime("The chunk returned too much at once"))
}

/// The bytecode of a source that compiles: an expression, or a whole script. A
/// lieutenant is the same source every few ticks, and compiling takes as long
/// as running it.
fn compiled(source: &str) -> Option<Rc<[u8]>> {
    const KEPT: usize = 24;
    thread_local! {
        static COMPILED: RefCell<Vec<(Box<str>, Rc<[u8]>)>> = const { RefCell::new(Vec::new()) };
    }
    COMPILED.with_borrow_mut(|kept| {
        if let Some(place) = kept.iter().position(|(s, _)| **s == *source) {
            // The one that was not used for longest is the first to go.
            kept[place..].rotate_left(1);
            return kept.last().map(|(_, bytecode)| bytecode.clone());
        }
        let compiler = Compiler::new();
        let bytecode = compiler.compile(format!("return {source}")).or_else(|_| compiler.compile(source)).ok()?;
        let bytecode: Rc<[u8]> = bytecode.into();
        if kept.len() == KEPT {
            kept.remove(0);
        }
        kept.push((source.into(), bytecode.clone()));
        Some(bytecode)
    })
}

/// Set the global `ctx`, with a table in it for every group (`behaviors.`).
unsafe fn put_ctx(state: *mut lua_State, functions: &[&str], names: &[CString]) {
    unsafe {
        ffi::lua_rawcheckstack(state, 6);
        ffi::lua_createtable(state, 0, functions.len() as c_int);
        for (i, (function, name)) in functions.iter().zip(names).enumerate() {
            let group = function.rsplit_once('.').map(|(group, _)| group);
            match group {
                Some(group) => {
                    push_text(state, group.as_bytes());
                    if ffi::lua_rawget(state, -2) == ffi::LUA_TNIL {
                        ffi::lua_pop(state, 1);
                        ffi::lua_createtable(state, 0, 0);
                        push_text(state, group.as_bytes());
                        ffi::lua_pushvalue(state, -2);
                        ffi::lua_rawset(state, -4);
                    }
                }
                None => ffi::lua_pushvalue(state, -1),
            }
            push_text(state, name.as_bytes());
            ffi::lua_pushinteger(state, i as ffi::lua_Integer);
            ffi::lua_pushcclosurek(state, call_game, name.as_ptr(), 1, None);
            ffi::lua_rawset(state, -3);
            ffi::lua_pop(state, 1);
        }
        ffi::lua_setglobal(state, c"ctx".as_ptr());
    }
}

/// The running script.
///
/// # Safety
/// Only from a function Lua called, and nothing that is done with it may run
/// Lua code: that could ask for it a second time.
unsafe fn running<'r>() -> &'r mut Run<'r, 'r> {
    unsafe { &mut *RUNNING.get().cast() }
}

/// Every function of `ctx`.
unsafe extern "C-unwind" fn call_game(state: *mut lua_State) -> c_int {
    unsafe {
        let run = running();
        let function = ffi::lua_tonumber(state, ffi::lua_upvalueindex(1)) as usize;
        run.arguments.clear();
        run.results.clear();
        let room = MOST_HANDED_OVER - run.handed_over;
        // The first is the `ctx` before the colon.
        let fits = (2..=ffi::lua_gettop(state)).all(|i| write(state, i, &mut run.arguments, ARGUMENT_DEPTH, room));
        run.handed_over += run.arguments.bytes().len().min(room);
        let done = match fits {
            true => (run.game)(function, run.arguments.bytes(), &mut run.results),
            false => Err("Script handed over too much in one run".into()),
        };
        if let Err(wrong) = done {
            complain(state, &wrong);
            drop(wrong);
            ffi::lua_error(state);
        }
        let mut results = In(run.results.bytes());
        let mut count = 0;
        while let Some(next) = results.next() {
            push(state, next, &mut results);
            count += 1;
        }
        count
    }
}

/// Luau calls this at every loop and call of a script, and inside long pattern
/// matches.
unsafe extern "C-unwind" fn interrupt(state: *mut lua_State, collecting: c_int) {
    // While it collects garbage an error would leave it half done.
    if collecting >= 0 {
        return;
    }
    unsafe {
        let run = running();
        run.instructions = run.instructions.saturating_add(1);
        if run.took_too_long || run.instructions.is_multiple_of(16) && run.is_late() {
            fail(state, TOO_LONG);
        }
        if run.instructions > run.allowed {
            fail(state, "Script exceeded instruction limit");
        }
    }
}

const TOO_LONG: &str = "Script took too long";

// ---------------------------------------------------------------------------
// Luau does not call `interrupt` inside its own library. These functions can
// keep at it there for hours.
// ---------------------------------------------------------------------------

/// Put a check before each of them. It then runs the function in its own
/// place, so that errors name it and the line as ever.
unsafe fn put_guards(state: *mut lua_State) {
    let guards: [(&CStr, &CStr, ffi::lua_CFunction); 4] = [
        (c"table", c"move", guarded_move),
        (c"table", c"sort", guarded_sort),
        (c"string", c"find", guarded_search),
        (c"string", c"split", guarded_search),
    ];
    unsafe {
        ffi::lua_rawcheckstack(state, 4);
        for (library, name, guard) in guards {
            ffi::lua_getglobal(state, library.as_ptr());
            push_text(state, name.to_bytes());
            push_text(state, name.to_bytes());
            ffi::lua_rawget(state, -3);
            ffi::lua_pushcclosurek(state, guard, name.as_ptr(), 1, None);
            ffi::lua_rawset(state, -3);
            ffi::lua_pop(state, 1);
        }
    }
}

unsafe fn guarded(state: *mut lua_State) -> c_int {
    unsafe {
        match ffi::lua_tocfunction(state, ffi::lua_upvalueindex(1)) {
            Some(function) => function(state),
            None => 0,
        }
    }
}

/// `table.move` goes through every place it is told, also where nothing is.
unsafe extern "C-unwind" fn guarded_move(state: *mut lua_State) -> c_int {
    unsafe {
        if ffi::lua_tonumber(state, 3) - ffi::lua_tonumber(state, 2) > 1e6 {
            fail(state, "too many elements to move");
        }
        guarded(state)
    }
}

/// Looking for a long text in a long text takes as long as both together
/// multiplied.
unsafe extern "C-unwind" fn guarded_search(state: *mut lua_State) -> c_int {
    unsafe {
        let length = |index| match ffi::lua_type(state, index) {
            ffi::LUA_TSTRING => ffi::lua_objlen(state, index),
            _ => 0,
        };
        if length(1).saturating_mul(length(2)) > 1 << 30 {
            fail(state, "text too long to search");
        }
        guarded(state)
    }
}

/// Comparing long texts takes long, and sorting compares often.
unsafe extern "C-unwind" fn guarded_sort(state: *mut lua_State) -> c_int {
    unsafe extern "C-unwind" fn less(state: *mut lua_State) -> c_int {
        unsafe {
            if running().is_late() {
                fail(state, TOO_LONG);
            }
            let is_less = ffi::lua_lessthan(state, 1, 2);
            ffi::lua_pushboolean(state, is_less);
            1
        }
    }
    unsafe {
        if ffi::lua_gettop(state) == 1 {
            ffi::lua_pushcclosurek(state, less, ptr::null(), 0, None);
        }
        guarded(state)
    }
}

unsafe fn fail(state: *mut lua_State, wrong: &str) -> ! {
    unsafe {
        complain(state, wrong);
        ffi::lua_error(state)
    }
}

/// Push a message, with the line of the script it is about.
unsafe fn complain(state: *mut lua_State, wrong: &str) {
    unsafe {
        ffi::lua_rawcheckstack(state, 4);
        for level in 0..4 {
            let mut length = 0;
            ffi::luaL_where(state, level);
            ffi::lua_tolstring(state, -1, &mut length);
            if length > 0 || level == 3 {
                break;
            }
            ffi::lua_pop(state, 1);
        }
        push_text(state, wrong.as_bytes());
        ffi::lua_concat(state, 2);
    }
}

/// Write the value at `index` of the stack. Runs no Lua code. Returns false
/// when it takes more than `room` bytes altogether.
unsafe fn write(state: *mut lua_State, index: c_int, out: &mut Out, depth: u32, room: usize) -> bool {
    unsafe {
        let kind = ffi::lua_type(state, index);
        match kind {
            ffi::LUA_TNIL | ffi::LUA_TNONE => out.nil(),
            ffi::LUA_TBOOLEAN => out.bool(ffi::lua_toboolean(state, index) != 0),
            ffi::LUA_TNUMBER => out.number(ffi::lua_tonumber(state, index)),
            ffi::LUA_TSTRING => {
                let mut length = 0;
                let text = ffi::lua_tolstring(state, index, &mut length);
                if length > room {
                    return false;
                }
                out.text(std::slice::from_raw_parts(text.cast(), length));
            }
            ffi::LUA_TTABLE if depth > 0 => {
                ffi::lua_rawcheckstack(state, 4);
                let place = out.open_table();
                let mut count = 0;
                ffi::lua_pushnil(state);
                while ffi::lua_next(state, index) != 0 {
                    let value = ffi::lua_gettop(state);
                    if !write(state, value - 1, out, 0, room) || !write(state, value, out, depth - 1, room) {
                        return false;
                    }
                    count += 1;
                    ffi::lua_pop(state, 1);
                }
                out.close_table(place, count);
            }
            _ => {
                let name = CStr::from_ptr(ffi::lua_typename(state, kind)).to_string_lossy();
                out.opaque(&name, &format!("{name}: {:?}", ffi::lua_topointer(state, index)));
            }
        }
        out.bytes().len() <= room
    }
}

/// Push the value that begins with `next`.
unsafe fn push(state: *mut lua_State, next: Next, rest: &mut In) {
    unsafe {
        ffi::lua_rawcheckstack(state, 4);
        match next {
            Next::Nil | Next::Opaque(..) => ffi::lua_pushnil(state),
            Next::Bool(b) => ffi::lua_pushboolean(state, b as c_int),
            Next::Number(n) => ffi::lua_pushnumber(state, n),
            Next::Text(s) => push_text(state, s),
            Next::List(count) => {
                ffi::lua_createtable(state, count as c_int, 0);
                for i in 1..=count {
                    let Some(value) = rest.next() else { break };
                    push(state, value, rest);
                    ffi::lua_rawseti(state, -2, i as ffi::lua_Integer);
                }
            }
            Next::Table(count) => {
                ffi::lua_createtable(state, 0, count as c_int);
                for _ in 0..count {
                    let Some(key) = rest.next() else { break };
                    push(state, key, rest);
                    let Some(value) = rest.next() else { break };
                    push(state, value, rest);
                    ffi::lua_rawset(state, -3);
                }
            }
        }
    }
}

unsafe fn push_text(state: *mut lua_State, text: &[u8]) {
    unsafe { ffi::lua_pushlstring(state, text.as_ptr().cast::<c_char>(), text.len()) };
}
