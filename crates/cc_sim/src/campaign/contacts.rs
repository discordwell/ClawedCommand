//! Contacts: what the enemy's liars put on the detectors. A wave with a
//! `contact` shows through the fog before anybody has seen it, whether it is
//! there or not. Who goes and looks finds out, and Kelpie hears it from afar.

use bevy::prelude::*;

use cc_core::components::{Building, Dead, HeroIdentity, Owner, Position, StatModifiers, UnitType, WaveMember};
use cc_core::coords::WorldPos;
use cc_core::hero::HeroId;
use cc_core::mission::Contact;

use super::instincts::square;
use super::state::CampaignState;
use super::wave_spawner::WaveTracker;

/// How near the player's own must come to see whether anybody is there
/// (tiles): nearer than they see in thick fog, so that one sees it come apart.
const EYES: i32 = 5;
/// The same for a building, which only notices who stands before it.
const WALLS: i32 = 3;

/// Nobody knows yet whether this one is there.
#[derive(Component, Debug, Clone, Copy)]
pub struct Unproven(pub Contact);

/// Found out to be there. Its mark stays, so that others can be sent.
#[derive(Component, Debug)]
pub struct Proven;

/// Message: a made-up wave came apart, here.
#[derive(Message)]
pub struct ContactFaded {
    pub at: Vec<WorldPos>,
}

pub fn mark(commands: &mut Commands, unit: Entity, contact: Contact) {
    let mut unit = commands.entity(unit);
    unit.insert(Unproven(contact));
    if contact.made_up {
        unit.insert(StatModifiers { invulnerable: true, cannot_attack: true, ..default() });
    }
}

/// Find out about contacts somebody came near to: all of the wave at once.
#[allow(clippy::type_complexity)]
pub fn contact_system(
    mut commands: Commands,
    mut waves: ResMut<WaveTracker>,
    mut campaign: ResMut<CampaignState>,
    mut faded: MessageWriter<ContactFaded>,
    contacts: Query<(Entity, &Position, &WaveMember, &Unproven), Without<Dead>>,
    watchers: Query<
        (&Position, &Owner, Option<&HeroIdentity>, Has<Building>),
        (Or<(With<UnitType>, With<Building>)>, Without<Dead>),
    >,
) {
    let mut found: Vec<(&str, bool)> = Vec::new();
    for (_, pos, member, Unproven(contact)) in contacts.iter() {
        if found.iter().any(|(wave, _)| *wave == member.wave_id) {
            continue;
        }
        let known = watchers.iter().any(|(at, owner, hero, building)| {
            let sees = if building { WALLS } else { EYES };
            let hears = if hero.is_some_and(|h| h.hero_id == HeroId::Kelpie) { contact.heard } else { 0 };
            owner.player_id == 0
                && at.world.distance_squared(pos.world) <= square(sees.max(hears))
        });
        if known {
            found.push((&member.wave_id, contact.made_up));
        }
    }
    for (wave, made_up) in found {
        campaign.flags.insert(format!("known.{wave}"));
        let mut at = Vec::new();
        for (unit, pos, member, _) in contacts.iter() {
            if member.wave_id != wave {
                continue;
            }
            if made_up {
                at.push(pos.world);
                commands.entity(unit).despawn();
            } else {
                commands.entity(unit).remove::<Unproven>().insert(Proven);
            }
        }
        if made_up {
            if let Some((_, alive)) = waves.waves.get_mut(wave) {
                *alive = 0;
            }
            faded.write(ContactFaded { at });
        }
    }
}
