-- @name: strategy
-- @events: on_tick
-- @interval: 10
-- @faction: The Clawed
-- @mix: Quillback:2,Shrieker:2,Plaguetail:2
-- @workers: 5
-- Intent: Hold a spined line and push only when clearly ahead or late.

ctx:blackboard_set("posture", "hold")
ctx:blackboard_set("push_ratio", 1.6)
ctx:blackboard_set("push_tick", 5000)
ctx:blackboard_set("hold_dist", 7)
ctx:blackboard_set("tech_building", "JunkTransmitter")
ctx:blackboard_set("tech_units", "Quillback,Shrieker,Whiskerwitch")
