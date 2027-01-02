//! The machine that runs Lua scripts, and what it and the game say to each
//! other.
//!
//! Natively the machine is part of the game. In a browser it is a program of
//! its own beside it (`src/browser.rs`), because Luau does not compile for the
//! game's target. Both are this same code, and both talk to the game in the
//! same bytes ([`wire`]), so a script does the same in either.

pub mod wire;

#[cfg(any(not(target_arch = "wasm32"), target_os = "emscripten"))]
mod machine;
#[cfg(any(not(target_arch = "wasm32"), target_os = "emscripten"))]
pub use machine::{load, run, state};

#[cfg(all(target_arch = "wasm32", not(target_os = "emscripten")))]
mod page;
#[cfg(all(target_arch = "wasm32", not(target_os = "emscripten")))]
pub use page::{load, run, state};

/// Whether scripts can run. Natively they always can.
#[derive(Debug, Clone, PartialEq)]
pub enum LuaState {
    NotLoaded,
    Loading,
    Ready,
    Failed(String),
}

/// A script, and what it may do.
#[derive(Clone, Copy)]
pub struct Job<'a> {
    /// Stands before the line number in an error.
    pub name: &'a str,
    pub source: &'a str,
    /// How often the script may loop or call before it is stopped.
    pub instructions: u32,
    /// The functions of `ctx`, as the script writes them: `my_units`,
    /// `behaviors.kite_squad`. The machine calls them by their place here.
    pub functions: &'a [&'a str],
}

/// Why a script did not run to its end.
#[derive(Debug, Clone, PartialEq)]
pub enum Failure {
    /// What Lua says about it.
    Error(String),
    /// It held everything up for longer than [`MOST_TIME`].
    TookTooLong(String),
    /// It did not run: the browser does not have the machine yet.
    NotReady(LuaState),
}

/// The game, for a running script: carries out a function of the job with
/// these arguments, writes what it returns, or says what is wrong.
pub type Game<'a> = dyn FnMut(usize, &[u8], &mut wire::Out) -> Result<(), String> + 'a;

/// A script that holds more than this is stopped.
pub const MOST_MEMORY: usize = 16 << 20;
/// The instructions alone do not bound the time: one can copy megabytes.
pub const MOST_TIME: std::time::Duration = std::time::Duration::from_secs(2);
/// The most a script can hand to the game in one run, in bytes.
pub const MOST_HANDED_OVER: usize = 4 << 20;
