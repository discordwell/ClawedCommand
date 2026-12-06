-- @name: strategy
-- @events: on_tick
-- @interval: 10
-- @faction: The Clawed
-- @mix: Shrieker:3,Plaguetail:3,Quillback:2
-- @workers: 5
-- Intent: Shrieker and Plaguetail ranged ball behind Quillback spines, timing push.

ctx:blackboard_set("posture", "timing")
ctx:blackboard_set("push_ratio", 1.2)
ctx:blackboard_set("push_min", 8)
ctx:blackboard_set("fallback_ratio", 0.7)
ctx:blackboard_set("tech_building", "JunkTransmitter")
ctx:blackboard_set("tech_units", "Shrieker,Shrieker,Quillback")
