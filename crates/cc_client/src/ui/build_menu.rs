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
    fit: Res<super::kit::Fit>,
    mut hint: Query<(&mut Text, &mut Visibility, &mut Node), With<PlacementHint>>,
) {
    // Over the panel of the worker: the goal line has the top.
    let over = Val::Px(if fit.low { 72.0 } else if fit.narrow { 206.0 } else { 196.0 });
    for (mut text, mut visibility, mut node) in hint.iter_mut() {
        if node.bottom != over {
            node.bottom = over;
        }
        if let InputMode::BuildPlacement { kind } = *input_mode {
            let way = if fit.fingers { ("Tap", "Hold") } else { ("Click", "Right-click") };
            text.0 = format!("{} where the {} goes. {}: never mind", way.0, kind.display_name(), way.1);
            *visibility = Visibility::Inherited;
        } else {
            visibility.set_if_neq(Visibility::Hidden);
        }
    }
}
