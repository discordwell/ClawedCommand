//! Campaign state as the flag and counter store for scripts.

use cc_core::explore::ScriptStore;

use super::state::CampaignState;

impl ScriptStore for CampaignState {
    fn flag(&self, name: &str) -> bool {
        self.flags.contains(name)
    }
    fn set_flag(&mut self, name: &str, on: bool) {
        if on {
            self.flags.insert(name.to_string());
        } else {
            self.flags.remove(name);
        }
    }
    fn persistent_flag(&self, name: &str) -> bool {
        self.persistent.flags.contains(name)
    }
    fn set_persistent_flag(&mut self, name: &str, on: bool) {
        if on {
            self.persistent.flags.insert(name.to_string());
        } else {
            self.persistent.flags.remove(name);
        }
    }
    fn counter(&self, name: &str) -> i64 {
        self.counters.get(name).copied().unwrap_or(0)
    }
    fn set_counter(&mut self, name: &str, value: i64) {
        self.counters.insert(name.to_string(), value);
    }
    fn persistent_counter(&self, name: &str) -> i64 {
        self.persistent.counters.get(name).copied().unwrap_or(0)
    }
    fn set_persistent_counter(&mut self, name: &str, value: i64) {
        self.persistent.counters.insert(name.to_string(), value);
    }
    fn trigger_fired(&self, id: &str) -> bool {
        self.fired_triggers.contains(id)
    }
}
