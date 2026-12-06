-- @name: strategy
-- @events: on_tick
-- @interval: 10
-- @faction: The Murder
-- @mix: Sentinel:3,Rookclaw:2,Hootseer:1
-- @workers: 5
-- Intent: Sentinel line with Hootseer omens, push late.

ctx:blackboard_set("posture", "hold")
ctx:blackboard_set("push_ratio", 1.6)
ctx:blackboard_set("push_tick", 5000)
ctx:blackboard_set("hold_dist", 7)
ctx:blackboard_set("tech_building", "AntennaArray")
ctx:blackboard_set("tech_units", "Hootseer,Dusktalon")
