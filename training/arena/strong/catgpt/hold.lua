-- @name: strategy
-- @events: on_tick
-- @interval: 10
-- @faction: catGPT
-- @mix: Chonk:2,Hisser:3
-- @workers: 5
-- Intent: Total Hold, re-derived: hold a line in front of base and push only when clearly ahead or late.

ctx:blackboard_set("posture", "hold")
ctx:blackboard_set("push_ratio", 1.6)
ctx:blackboard_set("push_tick", 5000)
ctx:blackboard_set("hold_dist", 7)
