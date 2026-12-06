-- @name: strategy
-- @events: on_tick
-- @interval: 10
-- @faction: LLAMA
-- @mix: Bandit:3,GreaseMonkey:3,Wrecker:2
-- @workers: 5
-- Intent: Junk raid: Bandits and Wreckers in front of kiting Grease Monkeys, timing push.

ctx:blackboard_set("posture", "timing")
ctx:blackboard_set("push_ratio", 1.2)
ctx:blackboard_set("push_min", 8)
ctx:blackboard_set("fallback_ratio", 0.7)
