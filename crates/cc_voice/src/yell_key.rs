//! The key that yells also passes over a talk. The press that did so is no yell,
//! though the key is still down when the field is there, and one more short press
//! right after it is none either.

/// A press shorter than this is a tap.
pub const TAP_SECS: f32 = 0.35;
/// Who taps so soon after a talk still wants to pass over it.
const PASSING_SECS: f32 = 1.5;

/// One picture counts for no more than this: in a page that stutters a tap
/// would look like a hold.
const ONE_PICTURE_SECS: f32 = 0.1;

#[derive(Default)]
pub struct YellKey {
    press: Option<Press>,
    /// When one could last not yell.
    shut: f32,
    /// The last time anybody asked.
    seen: f32,
}

struct Press {
    since: f32,
    /// How long it has been down.
    held: f32,
    /// It was pressed for something else.
    other: bool,
}

impl YellKey {
    /// Whether the key, `down` or not, yells now. `open`: there is somebody to yell at.
    pub fn yells(&mut self, down: bool, open: bool, now: f32) -> bool {
        let passed = (now - self.seen).min(ONE_PICTURE_SECS);
        self.seen = now;
        if !open {
            self.shut = now;
        }
        if !down {
            self.press = None;
            return false;
        }
        let press = match &mut self.press {
            Some(press) => {
                press.held += passed;
                press
            }
            none => none.insert(Press { since: now, held: 0.0, other: false }),
        };
        press.other |= !open;
        let soon = press.since < self.shut + PASSING_SECS;
        !press.other && (!soon || press.held > TAP_SECS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whether anything was yelled, at twenty pictures a second, or at those
    /// that are left where a page stutters: the talk ends at 1.0, and the key is
    /// down from one time to the other.
    fn yelled(key: (f32, f32), stutter: (f32, f32)) -> bool {
        let mut yell = YellKey::default();
        let pictures = (0..100).map(|i| i as f32 * 0.05).filter(|t| !(stutter.0..stutter.1).contains(t));
        pictures.fold(false, |heard, now| yell.yells((key.0..key.1).contains(&now), now >= 1.0, now) || heard)
    }

    const NEVER: (f32, f32) = (0.0, 0.0);

    /// Regression: the Space that passed over the first talk also opened the ear,
    /// and then there stood "I heard nothing. Hold, yell, let go."
    #[test]
    fn the_press_that_passes_over_a_talk_is_no_yell() {
        assert!(!yelled((0.9, 2.0), NEVER), "it is still down when the talk is over");
        assert!(!yelled((1.5, 1.7), NEVER), "and once more, for good measure");
        assert!(!yelled((1.5, 2.2), (1.56, 2.14)), "a picture took half a second");
    }

    #[test]
    fn who_holds_it_yells_even_right_after_a_talk_and_later_at_once() {
        assert!(yelled((1.2, 2.0), NEVER));
        assert!(yelled((3.0, 3.1), NEVER));
    }
}
