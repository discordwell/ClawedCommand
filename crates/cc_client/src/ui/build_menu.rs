use bevy::prelude::*;

use crate::input::InputMode;

/// Says what the next click does while a building is being placed.
#[derive(Component)]
pub struct PlacementHint;

pub fn spawn_placement_hint(mut commands: Commands) {
    commands.spawn((
        PlacementHint,
        Text::new(""),
        TextColor(Color::srgb(1.0, 0.92, 0.6)),
        TextFont {
            font_size: 17.0,
            ..default()
        },
        TextShadow::default(),
        Node {
            position_type: PositionType::Absolute,
            // Over the panel of the worker: the goal line has the top.
            bottom: Val::Px(196.0),
            left: Val::Px(0.0),
            right: Val::Px(0.0),
            ..default()
        },
        TextLayout::new_with_justify(Justify::Center),
        Visibility::Hidden,
    ));
}

pub fn update_placement_hint(
    input_mode: Res<InputMode>,
    mut hint: Query<(&mut Text, &mut Visibility), With<PlacementHint>>,
) {
    for (mut text, mut visibility) in hint.iter_mut() {
        if let InputMode::BuildPlacement { kind } = *input_mode {
            text.0 = format!("Click where the {} goes. Right-click: never mind", kind.display_name());
            *visibility = Visibility::Inherited;
        } else {
            visibility.set_if_neq(Visibility::Hidden);
        }
    }
}
