-- @name: strategy
-- @events: on_tick
-- @interval: 10
-- @faction: The Clawed
-- @mix: Swarmer:5,Plaguetail:2
-- @workers: 3
-- Intent: Swarmer flood: cheap fast mice overwhelm before tier-two units exist.

ctx:blackboard_set("posture", "timing")
ctx:blackboard_set("push_ratio", 0.8)
ctx:blackboard_set("push_min", 8)
ctx:blackboard_set("fallback_ratio", 0.3)
ctx:blackboard_set("workers", 6)
