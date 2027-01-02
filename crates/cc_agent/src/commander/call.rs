//! A tool call that never blocks: it is answered at once, or it looks again
//! between two pictures of the game until it has its answer. In the page there
//! is only the one thread, and the game is drawn on it.

use bevy::prelude::*;

use super::ToolOutput;

/// Looks at the world, `now` in real seconds, and answers when it can.
pub type Waiting = Box<dyn FnMut(&mut World, f64) -> Option<ToolOutput> + Send>;

pub enum Call {
    Done(ToolOutput),
    Waits(Waiting),
}

impl Call {
    /// Look now, and again later if there is no answer yet.
    pub fn until(
        world: &mut World,
        now: f64,
        mut look: impl FnMut(&mut World, f64) -> Option<ToolOutput> + Send + 'static,
    ) -> Self {
        match look(world, now) {
            Some(out) => Self::Done(out),
            None => Self::Waits(Box::new(look)),
        }
    }

    /// Something more to do with the answer, once it is there.
    pub fn then(self, world: &mut World, more: impl FnOnce(&mut World, ToolOutput) -> ToolOutput + Send + 'static) -> Self {
        match self {
            Self::Done(out) => Self::Done(more(world, out)),
            Self::Waits(mut look) => {
                let mut more = Some(more);
                Self::Waits(Box::new(move |world, now| {
                    let out = look(world, now)?;
                    Some(match more.take() {
                        Some(more) => more(world, out),
                        None => out,
                    })
                }))
            }
        }
    }

    pub fn error(message: impl Into<String>) -> Self {
        Self::Done(ToolOutput::error(message))
    }
}

impl From<Result<serde_json::Value, String>> for Call {
    fn from(result: Result<serde_json::Value, String>) -> Self {
        Self::Done(match result {
            Ok(value) => ToolOutput::json(value),
            Err(why) => ToolOutput::error(why),
        })
    }
}
