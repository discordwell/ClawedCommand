//! Every order for the player's side as it is given, once, whoever gives it: the
//! player, Claude, or one of its lieutenants. The marks on the map, the signs
//! under the units and the lieutenants' panel are made from it.

use std::collections::HashMap;

use bevy::prelude::*;

use cc_core::commands::EntityId;
use cc_sim::campaign::front::start_marches_system;
use cc_sim::resources::{CommandQueue, Hand, Holds, QueuedCommand, SimClock, sent_by};

use crate::LOCAL_PLAYER;

/// An order for the player's side. Units that a stronger hand has are not in it:
/// they will not go.
#[derive(Message, Clone, Debug)]
pub struct Given {
    pub order: QueuedCommand,
    /// `None`: a habit of the simulation.
    pub hand: Option<Hand>,
}

/// How many orders were looked at.
#[derive(Resource, Default)]
pub struct Looked(u64);

/// Who leads the player's units while a Claude commands beside them.
#[derive(Resource, Default)]
pub struct Led {
    /// When a lieutenant sent this one last.
    by_lieutenant: HashMap<EntityId, u64>,
    /// When anybody but the player gave the last order.
    others: Option<u64>,
}

/// A lieutenant that says nothing for so long has let go of a unit, in ticks.
/// The ready ones say the same again after 25.
const LETS_GO: u64 = 40;
/// So long after the last order of somebody else it still matters whose a unit is.
const SHARED: u64 = 600;

impl Led {
    /// Whose hand one sees on a unit: the player's, as long as others must leave
    /// it alone, or a lieutenant's.
    pub fn hand_on(&self, unit: Entity, holds: &Holds) -> Option<Hand> {
        self.others?;
        let unit = EntityId::from_entity(unit);
        if holds.holder(&unit) == Some(Hand::Person) {
            return Some(Hand::Person);
        }
        self.by_lieutenant.contains_key(&unit).then_some(Hand::Lieutenant)
    }
}

pub struct OrdersGivenPlugin;

impl Plugin for OrdersGivenPlugin {
    fn build(&self, app: &mut App) {
        // What came between two pictures, before the simulation takes it: an army
        // sent far is split up there, each to a place of its own.
        let between = look_at_orders.before(start_marches_system);
        #[cfg(any(feature = "native", feature = "wasm-agent"))]
        let between = between.after(cc_agent::commander::orders::grant_wishes_system);
        app.add_message::<Given>()
            .init_resource::<Looked>()
            .init_resource::<Led>()
            .add_systems(FixedUpdate, between)
            .add_systems(
                Update,
                (
                    look_at_orders
                        .after(crate::input::mouse::handle_mouse_input)
                        .after(crate::input::keyboard::handle_keyboard),
                    see_who_leads,
                )
                    .chain(),
            );
    }
}

/// What was pushed into the queue since the last look.
pub fn look_at_orders(
    queue: Res<CommandQueue>,
    holds: Res<Holds>,
    mut looked: ResMut<Looked>,
    mut given: MessageWriter<Given>,
) {
    let fresh = (queue.pushed.saturating_sub(looked.0) as usize).min(queue.commands.len());
    if looked.0 != queue.pushed {
        looked.0 = queue.pushed;
    }
    for order in &queue.commands[queue.commands.len() - fresh..] {
        if order.player_id.is_some_and(|p| p != LOCAL_PLAYER) {
            continue;
        }
        let hand = Hand::of(order).filter(|h| *h != Hand::Lieutenant || order.by.is_some());
        let command = match hand {
            Some(hand) => holds.what_passes(hand, order.command.clone()),
            None => Some(order.command.clone()),
        };
        if let Some(command) = command {
            given.write(Given { order: QueuedCommand { command, ..order.clone() }, hand });
        }
    }
}

fn see_who_leads(mut given: MessageReader<Given>, clock: Res<SimClock>, mut led: ResMut<Led>) {
    let now = clock.tick;
    // Another battle began.
    if led.others.is_some_and(|at| now < at || now > at + SHARED) {
        *led = Led::default();
    }
    if !led.by_lieutenant.is_empty() {
        led.by_lieutenant.retain(|_, at| now <= *at + LETS_GO);
    }
    for Given { order, hand } in given.read() {
        let Some(hand) = hand else { continue };
        if *hand != Hand::Person {
            led.others = Some(now);
        }
        for unit in sent_by(&order.command) {
            if *hand == Hand::Lieutenant {
                led.by_lieutenant.insert(*unit, now);
            } else {
                led.by_lieutenant.remove(unit);
            }
        }
    }
}
