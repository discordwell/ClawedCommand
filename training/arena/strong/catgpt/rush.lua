-- @name: strategy
-- @events: on_tick
-- @interval: 10
-- @faction: catGPT
-- @mix: Nuisance:4,Hisser:1
-- @workers: 3
-- Intent: Three-worker Nuisance rush: hit before the opponent's first wave is out.

ctx:blackboard_set("posture", "timing")
ctx:blackboard_set("push_ratio", 0.8)
ctx:blackboard_set("push_min", 4)
ctx:blackboard_set("fallback_ratio", 0.3)
ctx:blackboard_set("workers", 6)
