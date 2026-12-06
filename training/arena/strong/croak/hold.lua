-- @name: strategy
-- @events: on_tick
-- @interval: 10
-- @faction: Croak
-- @mix: Croaker:3,Gulper:2,Regeneron:1
-- @workers: 5
-- Intent: Croaker battery behind Gulpers, push late.

ctx:blackboard_set("posture", "hold")
ctx:blackboard_set("push_ratio", 1.6)
ctx:blackboard_set("push_tick", 5000)
ctx:blackboard_set("hold_dist", 7)
ctx:blackboard_set("tech_building", "SunkenServer")
ctx:blackboard_set("tech_units", "Shellwarden,Eftsaber")
