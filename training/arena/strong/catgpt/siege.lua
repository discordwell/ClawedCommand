-- @name: strategy
-- @events: on_tick
-- @interval: 10
-- @faction: catGPT
-- @mix: Hisser:2,Chonk:1,Catnapper:2
-- @workers: 5
-- Intent: Counter-turtle: Catnapper siege naps outrange a held line, then the army walks in.

ctx:blackboard_set("posture", "timing")
ctx:blackboard_set("push_ratio", 1.0)
ctx:blackboard_set("push_min", 8)
ctx:blackboard_set("push_tick", 3500)
ctx:blackboard_set("siege", true)
ctx:blackboard_set("tech_building", "ServerRack")
ctx:blackboard_set("tech_units", "Catnapper")
ctx:blackboard_set("tech_tick", 600)
ctx:blackboard_set("research_building", "ScratchingPost")
ctx:blackboard_set("research", "SiegeTraining")
