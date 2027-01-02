//! How much of the talk the player wants: a row of three in the pause menu and
//! in the log. Kept between visits.

use bevy::prelude::*;

use cc_sim::campaign::air::Chatter;

use super::{campaign_save, kit};

const STORED_AS: &str = "chatter";
const CHOICES: [(Chatter, &str); 3] = [(Chatter::All, "all"), (Chatter::Some, "some"), (Chatter::None, "none")];

#[derive(Component)]
pub struct ChatterButton(Chatter);

pub fn register(app: &mut App) {
    let kept = campaign_save::read_setting(STORED_AS);
    let kept = kept.and_then(|text| CHOICES.iter().find(|(_, name)| *name == text.trim()).map(|(c, _)| *c));
    app.insert_resource(kept.unwrap_or_default()).add_systems(Update, (press, show).chain());
}

/// The row, as a child of any column.
pub fn spawn_row(parent: &mut ChildSpawnerCommands) {
    parent
        .spawn(Node { align_items: AlignItems::Center, column_gap: Val::Px(6.0), ..default() })
        .with_children(|row| {
            row.spawn((kit::label("CHATTER", 14.0, kit::FAINT), Node { width: Val::Px(70.0), ..default() }));
            for (chatter, name) in CHOICES {
                row.spawn((
                    ChatterButton(chatter),
                    Button,
                    Node {
                        padding: UiRect::axes(Val::Px(12.0), Val::Px(5.0)),
                        border_radius: BorderRadius::all(Val::Px(5.0)),
                        ..default()
                    },
                    BackgroundColor(kit::BUTTON),
                    children![kit::label(name, 14.0, kit::INK)],
                ));
            }
        });
}

fn press(buttons: Query<(&ChatterButton, &Interaction), Changed<Interaction>>, mut chatter: ResMut<Chatter>) {
    for (button, _) in buttons.iter().filter(|(_, i)| **i == Interaction::Pressed) {
        chatter.set_if_neq(button.0);
        let name = CHOICES.iter().find(|(c, _)| *c == button.0).map_or("", |(_, name)| name);
        if let Err(why) = campaign_save::write_setting(STORED_AS, name) {
            warn!("chatter is not kept: {why}");
        }
    }
}

fn show(chatter: Res<Chatter>, mut buttons: Query<(&ChatterButton, &Interaction, &mut BackgroundColor)>) {
    for (button, interaction, mut back) in &mut buttons {
        let color = match *interaction {
            _ if button.0 == *chatter => kit::BUTTON_MAIN,
            Interaction::None => kit::BUTTON,
            _ => kit::BUTTON_HOVER,
        };
        back.set_if_neq(BackgroundColor(color));
    }
}
