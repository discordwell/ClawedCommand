//! What a battle leaves to show around: the order that was the funniest, what
//! came of it, and the best moment. At the end the page makes a poster and a
//! short film of them on the end card (site/play/moment.js). Nothing is sent
//! anywhere.
//!
//! [`watch`] remembers orders and losses, [`album`] takes and keeps the
//! pictures, [`replay`] plays the moment once more, [`fun`] chooses the order
//! and finds the words.

pub mod album;
pub mod fun;
#[cfg(target_arch = "wasm32")]
mod page;
pub mod replay;
pub mod watch;

use bevy::prelude::*;

use cc_sim::campaign::state::{CampaignPhase, CampaignState, MissionResult};
use cc_sim::resources::GameState;

use crate::LOCAL_PLAYER;
use crate::ui::debrief::{DebriefBody, DebriefCard, skips_debrief};
use crate::ui::kit::{self, Fit};
use crate::watch::nobody_watches;

pub struct MomentsPlugin;

impl Plugin for MomentsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<watch::Battle>()
            .init_resource::<album::Album>()
            .init_resource::<replay::Tape>()
            .init_resource::<replay::Stage>()
            // A battle that is only watched leaves nothing of one's own to show.
            .add_systems(FixedPostUpdate, (replay::record, album::keep_clips).chain().run_if(nobody_watches))
            .add_systems(FixedUpdate, replay::act.run_if(replay::still_over).run_if(nobody_watches))
            .add_systems(First, album::put_the_eye_away)
            .add_systems(
                Update,
                (
                    watch::begin_anew,
                    watch::hear_orders,
                    watch::hear_talk,
                    watch::see_them_lie,
                    watch::see_them_fall,
                )
                    .chain()
                    .run_if(nobody_watches),
            )
            .add_systems(Update, fit_poster.run_if(resource_exists::<Fit>))
            // After everything has moved and before anything is drawn.
            .add_systems(SpawnScene, album::take.run_if(nobody_watches));
        #[cfg(any(feature = "native", feature = "wasm-agent"))]
        app.add_systems(
            Update,
            watch::claude_answers
                .after(watch::hear_orders)
                .run_if(resource_exists::<cc_agent::commander::session::Plan>),
        );
        #[cfg(target_arch = "wasm32")]
        page::register(app);
    }
}

/// Where the poster goes on an end card. The page lays it over this place.
#[derive(Component)]
pub struct PosterPlace;

/// The poster and the card, side by side or one over the other.
#[derive(Component)]
pub struct PosterRow;

/// An empty place for the poster. [`page`] opens it when there is one.
pub fn poster_place() -> impl Bundle {
    (PosterPlace, Node { display: Display::None, flex_shrink: 0.0, ..default() })
}

/// What holds [`poster_place`] and the card.
pub fn poster_row() -> impl Bundle {
    (
        PosterRow,
        kit::Scrolls,
        Node {
            max_width: Val::Percent(100.0),
            max_height: Val::Percent(100.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            column_gap: Val::Px(22.0),
            row_gap: Val::Px(12.0),
            ..default()
        },
    )
}

/// Under the picture, which is 4 by 5, are the buttons.
const UNDER_PICTURE: f32 = 56.0;

fn fit_poster(
    fit: Res<Fit>,
    mut rows: Query<&mut Node, (With<PosterRow>, Without<PosterPlace>, Without<DebriefCard>)>,
    mut places: Query<&mut Node, (With<PosterPlace>, Without<DebriefCard>)>,
    mut cards: Query<&mut Node, (With<DebriefCard>, Without<DebriefBody>)>,
    mut bodies: Query<&mut Node, (With<DebriefBody>, Without<PosterRow>, Without<PosterPlace>)>,
) {
    if !fit.is_changed() {
        return;
    }
    let upright = fit.narrow && !fit.low;
    // One over the other they are too high for a phone: then both move and not the card alone.
    let (moves, stays) = (Overflow::scroll_y(), Overflow::visible());
    for mut row in &mut rows {
        row.flex_direction = if upright { FlexDirection::Column } else { FlexDirection::Row };
        row.justify_content = if upright { JustifyContent::Start } else { JustifyContent::Center };
        row.overflow = if upright { moves } else { stays };
        row.height = if upright { Val::Auto } else { Val::Percent(100.0) };
    }
    for mut card in &mut cards {
        card.overflow = stays;
        card.max_height = if upright { Val::Auto } else { Val::Percent(100.0) };
        card.flex_shrink = if upright { 0.0 } else { 1.0 };
    }
    for mut body in &mut bodies {
        body.overflow = if upright { stays } else { moves };
        body.flex_shrink = if upright { 0.0 } else { 1.0 };
    }
    let width = if fit.low { 290.0 } else if fit.narrow { 330.0 } else { 432.0 };
    for mut place in &mut places {
        (place.width, place.height) = (Val::Px(width), Val::Px(width * 1.25 + UNDER_PICTURE));
    }
}

/// Whether the battle is over and its end card comes: won or lost.
pub fn over(game: &GameState, campaign: &CampaignState) -> Option<bool> {
    match (campaign.phase, game) {
        (CampaignPhase::Inactive, GameState::Victory { winner }) => Some(*winner == LOCAL_PLAYER),
        (CampaignPhase::Debriefing, _) if !skips_debrief(campaign) => {
            Some(campaign.last_mission_result == Some(MissionResult::Victory))
        }
        _ => None,
    }
}
