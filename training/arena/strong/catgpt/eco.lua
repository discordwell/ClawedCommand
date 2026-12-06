-- @name: strategy
-- @events: on_tick
-- @interval: 10
-- @faction: catGPT
-- @mix: Hisser:2,Chonk:2,FlyingFox:1
-- @workers: 7
-- Intent: Thirteen-worker economy into one large late push (the FSM trains 7, the plan the rest).

ctx:blackboard_set("posture", "hold")
ctx:blackboard_set("push_ratio", 1.4)
ctx:blackboard_set("push_tick", 4000)
ctx:blackboard_set("hold_dist", 6)
ctx:blackboard_set("tech_building", "ServerRack")
ctx:blackboard_set("tech_units", "FlyingFox,Mouser")
ctx:blackboard_set("workers", 13)
