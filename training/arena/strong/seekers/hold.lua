-- @name: strategy
-- @events: on_tick
-- @interval: 10
-- @faction: Seekers of the Deep
-- @mix: Ironhide:2,Warden:3,Cragback:1
-- @workers: 5
-- Intent: Dig in: held Wardens and Cragback behind Ironhide, push late.

ctx:blackboard_set("posture", "hold")
ctx:blackboard_set("push_ratio", 1.6)
ctx:blackboard_set("push_tick", 5000)
ctx:blackboard_set("hold_dist", 7)
ctx:blackboard_set("tech_building", "CoreTap")
ctx:blackboard_set("tech_units", "Cragback,Embermaw")
