use bevy::prelude::*;

/// Returns the faction accent color for a given act number.
pub fn faction_accent_color(act: u32) -> Color {
    match act {
        0 => Color::srgb(0.0, 0.8, 0.7), // Neutral teal
        1 => Color::srgb(1.0, 0.7, 0.2), // catGPT amber
        2 => Color::srgb(0.3, 0.7, 0.3), // Seekers green
        3 => Color::srgb(0.6, 0.3, 0.8), // Murder purple
        4 => Color::srgb(0.9, 0.6, 0.2), // LLAMA orange
        5 => Color::srgb(0.2, 0.7, 0.7), // Croak teal-green
        _ => Color::srgb(0.5, 0.5, 0.5),
    }
}

/// Whose face stands for an act.
pub fn face_of_act(act: u32) -> &'static str {
    match act {
        0 => "Kelpie",
        1 => "Felix Nine",
        2 => "Mother Granite",
        3 => "Rex Solstice",
        4 => "King Ringtail",
        5 => "The Eternal",
        _ => "Kelpie",
    }
}

/// Returns the display name for a given act number.
pub fn act_display_name(act: u32) -> &'static str {
    match act {
        0 => "PROLOGUE",
        1 => "ACT 1: AMONG CATS",
        2 => "ACT 2: THE MOUNTAIN'S PATIENCE",
        3 => "ACT 3: THE LIE THAT SEES",
        4 => "ACT 4: GARBAGE AND GLORY",
        5 => "ACT 5: STILL WATERS",
        _ => "UNKNOWN ACT",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faction_colors_all_acts() {
        for act in 0..=5 {
            let color = faction_accent_color(act);
            let srgba = color.to_srgba();
            assert!(srgba.red >= 0.0 && srgba.red <= 1.0);
        }
    }

    #[test]
    fn act_names_all_acts() {
        assert_eq!(act_display_name(0), "PROLOGUE");
        assert_eq!(act_display_name(1), "ACT 1: AMONG CATS");
        assert_eq!(act_display_name(5), "ACT 5: STILL WATERS");
        assert_eq!(act_display_name(99), "UNKNOWN ACT");
    }

    #[test]
    fn every_act_has_a_face() {
        assert!((0..=5).all(|act| crate::ui::portraits::file_of(face_of_act(act), cc_core::mission::Mood::Calm).is_some()));
    }
}
