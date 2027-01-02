//! The machine as a program for the browser. `site/play/luau.js` starts it and
//! carries the bytes between it and the game. What `tools/build_luau.sh` makes
//! of it is checked in, so building the page needs no C++ compiler.

#[cfg(target_os = "emscripten")]
mod exports {
    use std::cell::RefCell;

    use cc_lua::wire::{In, Next, Out};
    use cc_lua::{Failure, Job};

    unsafe extern "C" {
        /// Has the game carry out a function. Its answer is in [`ROOM`]
        /// afterwards: the results, or after a 1 what is wrong.
        fn game_call(function: usize, arguments: *const u8, length: usize) -> i32;
    }

    thread_local! {
        static ROOM: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    }

    /// Where the page puts the next `length` bytes: a job, or the game's answer.
    #[unsafe(no_mangle)]
    extern "C" fn luau_room(length: usize) -> *mut u8 {
        ROOM.with_borrow_mut(|room| {
            room.clear();
            room.resize(length, 0);
            room.as_mut_ptr()
        })
    }

    /// Run the job in [`ROOM`]. Returns where the outcome is, and its length before it.
    #[unsafe(no_mangle)]
    extern "C" fn luau_run() -> *const u8 {
        let job = ROOM.take();
        let outcome = match run(&job) {
            Ok(returned) => {
                let mut out = Out::default();
                out.bool(true);
                out.written(returned.bytes());
                out
            }
            Err(failure) => {
                let (late, text) = match failure {
                    Failure::Error(text) => (false, text),
                    Failure::TookTooLong(text) => (true, text),
                    Failure::NotReady(_) => unreachable!("this is the machine"),
                };
                let mut out = Out::default();
                out.bool(false);
                out.bool(late);
                out.text(text);
                out
            }
        };
        ROOM.with_borrow_mut(|room| {
            room.clear();
            room.extend_from_slice(&(outcome.bytes().len() as u32).to_le_bytes());
            room.extend_from_slice(outcome.bytes());
            room.as_ptr()
        })
    }

    fn run(job: &[u8]) -> Result<Out, Failure> {
        let mut job = In(job);
        let mut text = || match job.next() {
            Some(Next::Text(s)) => str::from_utf8(s).unwrap_or(""),
            _ => "",
        };
        let (name, source) = (text(), text());
        let instructions = match job.next() {
            Some(Next::Number(n)) => n as u32,
            _ => 0,
        };
        let mut functions = Vec::new();
        while let Some(Next::Text(s)) = job.next() {
            functions.push(str::from_utf8(s).unwrap_or(""));
        }
        let job = Job { name, source, instructions, functions: &functions };
        cc_lua::run(&job, &mut |function, arguments, results| {
            // SAFETY: the page reads the arguments before it returns.
            let wrong = unsafe { game_call(function, arguments.as_ptr(), arguments.len()) };
            ROOM.with_borrow(|room| match wrong {
                0 => {
                    results.written(room);
                    Ok(())
                }
                _ => Err(String::from_utf8_lossy(room).into_owned()),
            })
        })
    }
}

fn main() {}
