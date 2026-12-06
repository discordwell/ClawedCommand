-- @name: strategy
-- @events: on_tick
-- @interval: 10
-- @faction: Croak
-- @mix: Regeneron:3,Croaker:3,Leapfrog:1
-- @workers: 5
-- Intent: Regenerating axolotl front with Croaker artillery, timing push.

ctx:blackboard_set("posture", "timing")
ctx:blackboard_set("push_ratio", 1.2)
ctx:blackboard_set("push_min", 8)
ctx:blackboard_set("fallback_ratio", 0.7)
