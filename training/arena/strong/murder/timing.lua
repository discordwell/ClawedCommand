-- @name: strategy
-- @events: on_tick
-- @interval: 10
-- @faction: The Murder
-- @mix: Rookclaw:3,Sentinel:3,Magpike:1
-- @workers: 5
-- Intent: Crow strike: Rookclaw divers with Sentinel fire, timing push.

ctx:blackboard_set("posture", "timing")
ctx:blackboard_set("push_ratio", 1.2)
ctx:blackboard_set("push_min", 8)
ctx:blackboard_set("fallback_ratio", 0.7)
