-- @name: strategy
-- @events: on_tick
-- @interval: 10
-- @faction: Seekers of the Deep
-- @mix: Sapjaw:3,Ironhide:2,Warden:2
-- @workers: 5
-- Intent: Badger brawl: Sapjaw and Ironhide front with Warden fire, timing push.

ctx:blackboard_set("posture", "timing")
ctx:blackboard_set("push_ratio", 1.2)
ctx:blackboard_set("push_min", 8)
ctx:blackboard_set("fallback_ratio", 0.7)
