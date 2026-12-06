-- @name: strategy
-- @events: on_tick
-- @interval: 10
-- @faction: LLAMA
-- @mix: GreaseMonkey:3,HeapTitan:2,Bandit:1
-- @workers: 5
-- Intent: Heap Titan wall with Grease Monkey fire, push late.

ctx:blackboard_set("posture", "hold")
ctx:blackboard_set("push_ratio", 1.6)
ctx:blackboard_set("push_tick", 5000)
ctx:blackboard_set("hold_dist", 7)
ctx:blackboard_set("tech_building", "JunkServer")
ctx:blackboard_set("tech_units", "DumpsterDiver")
