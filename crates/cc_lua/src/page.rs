//! The machine, seen from the game in a browser: `site/play/luau.js` fetches
//! and holds it, and this side carries out what a script asks of the game.

use std::cell::{Cell, RefCell};
use std::ptr::NonNull;

use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};

use crate::wire::{In, Next, Out};
use crate::{Failure, Game, Job, LuaState};

#[wasm_bindgen]
extern "C" {
    /// What `luau.js` gives: it runs a job and returns the outcome.
    #[derive(Clone)]
    type Machine;
    #[wasm_bindgen(method, catch)]
    fn run(this: &Machine, job: &[u8]) -> Result<Vec<u8>, JsValue>;

    /// The page's own way to `luau.js`. It gets what to call for the functions
    /// of `ctx`, and promises a [`Machine`].
    #[wasm_bindgen(js_name = ccLua, catch)]
    fn open(call: &JsValue) -> Result<js_sys::Promise, JsValue>;
}

thread_local! {
    static STATE: RefCell<LuaState> = const { RefCell::new(LuaState::NotLoaded) };
    static MACHINE: RefCell<Option<Machine>> = const { RefCell::new(None) };
    /// When fetching it last failed, in milliseconds.
    static FAILED: Cell<f64> = const { Cell::new(0.0) };
    /// The game, lent to the script that runs. It is not here while a function
    /// uses it, so nobody can have it twice.
    static LENT: Cell<Option<NonNull<Game<'static>>>> = const { Cell::new(None) };
}

pub fn state() -> LuaState {
    STATE.with_borrow(Clone::clone)
}

/// Fetch the machine, unless it is here or on its way. The game goes on
/// meanwhile. Call it as often as you like: after a failure it tries again
/// every few seconds.
pub fn load() {
    match state() {
        LuaState::Loading | LuaState::Ready => return,
        LuaState::Failed(_) if js_sys::Date::now() - FAILED.get() < 5_000.0 => return,
        LuaState::Failed(_) | LuaState::NotLoaded => {}
    }
    STATE.set(LuaState::Loading);
    spawn_local(async {
        // It stays for as long as the page does.
        let call = Closure::<dyn Fn(u32, Vec<u8>) -> Vec<u8>>::new(call).into_js_value();
        let opened = async { JsFuture::from(open(&call)?).await }.await;
        STATE.set(match opened {
            Ok(machine) => {
                MACHINE.set(Some(machine.unchecked_into()));
                LuaState::Ready
            }
            Err(e) => {
                FAILED.set(js_sys::Date::now());
                LuaState::Failed(text(&e))
            }
        });
    });
}

/// Run a script to its end. Returns what the chunk returned, as one value in
/// [`crate::wire`] bytes.
pub fn run(job: &Job, game: &mut Game) -> Result<Out, Failure> {
    let Some(machine) = MACHINE.with_borrow(Clone::clone) else {
        return Err(Failure::NotReady(state()));
    };
    let mut bytes = Out::default();
    bytes.text(job.name);
    bytes.text(job.source);
    bytes.number(job.instructions as f64);
    job.functions.iter().for_each(|f| bytes.text(f));

    /// Takes the game back, whatever happened.
    struct Loan(Option<NonNull<Game<'static>>>);
    impl Drop for Loan {
        fn drop(&mut self) {
            LENT.set(self.0);
        }
    }
    // SAFETY: only the lifetime changes. `_loan` ends before `game` does, and until then `game` is not used here.
    let lent = unsafe { std::mem::transmute::<&mut Game<'_>, &'static mut Game<'static>>(game) };
    let _loan = Loan(LENT.replace(Some(NonNull::from(lent))));

    let outcome = machine.run(bytes.bytes()).map_err(|e| {
        // A function of the game that never came back is the game's own failure.
        assert!(LENT.take().is_some(), "a function of ctx failed: {}", text(&e));
        Failure::Error(text(&e))
    })?;
    let mut outcome = In(&outcome);
    if let Some(Next::Bool(true)) = outcome.next() {
        let mut returned = Out::default();
        returned.written(outcome.0);
        return Ok(returned);
    }
    let late = matches!(outcome.next(), Some(Next::Bool(true)));
    let what = match outcome.next() {
        Some(Next::Text(what)) => String::from_utf8_lossy(what).into_owned(),
        _ => String::new(),
    };
    Err(if late { Failure::TookTooLong(what) } else { Failure::Error(what) })
}

/// A function of `ctx`, called by the script. The first byte of the answer
/// says whether what follows is the results or what is wrong.
fn call(function: u32, arguments: Vec<u8>) -> Vec<u8> {
    let Some(mut game) = LENT.take() else {
        return [b"\x01", "nothing is running".as_bytes()].concat();
    };
    // SAFETY: `run` lends it and waits. Taking it out of `LENT` keeps this the only one.
    let game_now = unsafe { game.as_mut() };
    let mut results = Out::default();
    let answer = match game_now(function as usize, &arguments, &mut results) {
        Ok(()) => [b"\x00", results.bytes()].concat(),
        Err(wrong) => [b"\x01", wrong.as_bytes()].concat(),
    };
    LENT.set(Some(game));
    answer
}

fn text(e: &JsValue) -> String {
    match e.dyn_ref::<js_sys::Error>() {
        Some(e) => String::from(e.message()),
        None => format!("{e:?}"),
    }
}
