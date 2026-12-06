-- @name: strategy
-- @events: on_tick
-- @interval: 10
-- @faction: catGPT
-- @mix: Hisser:3,Chonk:1,Nuisance:1
-- @workers: 5
-- Intent: Hisser-led timing push behind a Chonk wall once the square-law strength ratio favours us.

ctx:blackboard_set("posture", "timing")
ctx:blackboard_set("push_ratio", 1.2)
ctx:blackboard_set("push_min", 8)
ctx:blackboard_set("fallback_ratio", 0.7)
