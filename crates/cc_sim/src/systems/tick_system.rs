use bevy::prelude::*;

use crate::resources::{SimClock, Holds};

pub fn tick_system(mut clock: ResMut<SimClock>, mut holds: ResMut<Holds>) {
    clock.tick += 1;
    holds.tick();
}
