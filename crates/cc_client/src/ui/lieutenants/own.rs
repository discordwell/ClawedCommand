//! The lieutenants a player has written. They come along into every battle, also
//! after a reload: the page keeps them, and nobody else does.

use bevy::prelude::*;
use serde::{Deserialize, Serialize};

use cc_agent::commander::frontier::bring_along;
use cc_agent::script_registry::ScriptRegistry;

use crate::LOCAL_PLAYER;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Own {
    name: String,
    text: String,
    on: bool,
}

/// `None`: nobody has looked yet what the page keeps.
#[derive(Resource, Default)]
pub struct OwnLieutenants(Option<Vec<Own>>);

impl OwnLieutenants {
    fn all(&mut self) -> &mut Vec<Own> {
        self.0.get_or_insert_with(|| read().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default())
    }

    fn write(&self) {
        if let Some(text) = self.0.as_ref().and_then(|all| serde_json::to_string(all).ok()) {
            keep(&text);
        }
    }

    /// This text was kept. A `new` one is the player's own from now on; one of a
    /// Claude that was only changed stays the Claude's.
    pub fn kept(&mut self, name: &str, text: &str, new: bool) {
        let all = self.all();
        match all.iter_mut().find(|own| own.name == name) {
            Some(own) => own.text = text.into(),
            None if new => all.push(Own { name: name.into(), text: text.into(), on: true }),
            None => return,
        }
        self.write();
    }

    pub fn switched(&mut self, name: &str, on: bool) {
        if let Some(own) = self.all().iter_mut().find(|own| own.name == name) {
            own.on = on;
            self.write();
        }
    }

    pub fn dismissed(&mut self, name: &str) {
        self.all().retain(|own| own.name != name);
        self.write();
    }
}

/// A battle begins: they come along.
pub fn come_along(world: &mut World) {
    // A battle that is only watched has its own.
    if !world.contains_resource::<ScriptRegistry>() || world.contains_resource::<crate::watch::Watching>() {
        return;
    }
    let all = world.get_resource_or_insert_with(OwnLieutenants::default).all().clone();
    for own in all {
        if world.resource::<ScriptRegistry>().find_for(LOCAL_PLAYER, &own.name).is_none() {
            bring_along(world, &own.name, &own.text, own.on);
        }
    }
}

#[cfg(target_arch = "wasm32")]
const KEY: &str = "cc.lieutenants";

#[cfg(target_arch = "wasm32")]
fn read() -> Option<String> {
    web_sys::window()?.local_storage().ok()??.get_item(KEY).ok()?
}

#[cfg(target_arch = "wasm32")]
fn keep(text: &str) {
    if let Some(Ok(Some(store))) = web_sys::window().map(|w| w.local_storage()) {
        let _ = store.set_item(KEY, text);
    }
}

/// On a desk scripts are kept in files (`cc_agent::script_persistence`).
#[cfg(not(target_arch = "wasm32"))]
fn read() -> Option<String> {
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn keep(_text: &str) {}
