//! Plain sentences for everyone, with no model behind them.
//!
//! ```text
//! sentence ─► read ─► clauses ─► carry_out ─► commands, marks, duties
//!    lexicon ─┘          field ────┘   │
//!                                       └─► answer ─► one line from Le Chat
//! ```
//!
//! [`read()`] turns words into [`read::Clause`]s with the tables of
//! [`lexicon`] and [`talk`]; [`act::carry_out`] resolves them on a
//! [`field::Field`], a small picture of who is where; [`answer`] says what
//! came of it. Speech goes through [`careful::catch`] first, which undoes what a
//! microphone makes of names (`mishear`). All of that is data and pure functions: `examples/words.rs`
//! runs it on a mission without the game. [`world`] is the part that knows
//! the running game.

pub mod act;
pub mod answer;
pub mod careful;
pub mod duties;
pub mod field;
pub mod lexicon;
mod mishear;
mod phrases;
pub mod places;
pub mod read;
pub mod strike;
pub mod suggest;
pub mod talk;
pub mod world;

pub(crate) use act::faction_of as field_faction;
pub use careful::{catch, read_heard};
pub use field::Field;
pub use read::read;
