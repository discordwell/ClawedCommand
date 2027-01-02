-- Leads the fighters as one body: all at the same enemy, back to the towers when
-- they are too many, at the enemy's base when they are told to.
-- Flags, set with ctx:blackboard_set from a command:
--   mode      "defend" (at first), "attack", "hold" (nobody leaves the rally)
--   rally_x, rally_y    where they gather; at first before the base
--   goal_x, goal_y      where they attack; at first the enemy's base
--   militia   false: the workers never help when the base is about to fall
-- Whoever is in the squad "own" is yours alone: the captain leaves them be.
local function flag(name, default)
  local v = ctx:blackboard_get(name)
  if type(default) == "number" and type(v) == "string" then v = tonumber(v) end
  if v == nil or (default ~= nil and type(v) ~= type(default)) then return default end
  return v
end
local own = {}
for _, id in ipairs(ctx:squad_units("own") or {}) do own[id] = true end
local army, sx, sy, strength = {}, 0, 0, 0
for _, u in ipairs(ctx:my_units()) do
  if u.kind ~= SIDE.worker and not own[u.id] then
    army[#army + 1] = u
    sx, sy = sx + u.x, sy + u.y
    strength = strength + u.hp * u.damage
  end
end
local cx, cy = sx / math.max(#army, 1), sy / math.max(#army, 1)
local function ids(list)
  local out = {}
  for i, u in ipairs(list) do out[i] = u.id end
  return out
end
local function d2(a, x, y) return (a.x - x) ^ 2 + (a.y - y) ^ 2 end

local houses = ctx:my_buildings()
if #army == 0 and houses[1] then cx, cy = houses[1].x, houses[1].y end
local home = houses[1] or { x = cx, y = cy }
for _, b in ipairs(houses) do if b.kind == SIDE.hq then home = b end end
local w, h = ctx:map_size()
local rx = flag("rally_x", math.floor(home.x + (w / 2 - home.x) * 0.25))
local ry = flag("rally_y", math.floor(home.y + (h / 2 - home.y) * 0.25))
local gx, gy = flag("goal_x", ENEMY.x), flag("goal_y", ENEMY.y)
local mode = flag("mode", "defend")

-- Who is worth a fight: near the army, or at the base.
local near, threat = {}, 0
for _, e in ipairs(ctx:enemy_units()) do
  local close = d2(e, cx, cy) < 100
  if not close and mode ~= "hold" then
    for _, b in ipairs(houses) do if d2(e, b.x, b.y) < 64 then close = true break end end
  end
  if close then
    near[#near + 1] = e
    threat = threat + e.hp * e.damage
  end
end


-- The workers help when the base would fall without them.
local home_threat = 0
for _, e in ipairs(near) do if d2(e, home.x, home.y) < 90 then home_threat = home_threat + e.hp * e.damage end end
if home_threat > strength * 1.1 and flag("militia", true) then
  for _, u in ipairs(ctx:my_units(SIDE.worker)) do
    if not own[u.id] and d2(u, home.x, home.y) < 150 then
      local foe, best = nil, 64
      for _, e in ipairs(near) do
        local d = d2(e, u.x, u.y)
        if d < best then foe, best = e, d end
      end
      if foe then ctx:attack_units({ u.id }, foe.id) end
    end
  end
end

local last = ctx:blackboard_get("captain_sent") or -999
local function send(list, x, y, fight)
  if #list == 0 then return end
  if ctx:tick() - last < 25 and ctx:blackboard_get("captain_to") == x .. "," .. y then return end
  if fight then ctx:attack_move(ids(list), x, y) else ctx:move_units(ids(list), x, y) end
  ctx:blackboard_set("captain_sent", ctx:tick())
  ctx:blackboard_set("captain_to", x .. "," .. y)
end

if #army == 0 then return end
if #near > 0 then
  -- Too many, and there is a way home: fight beside the towers.
  if threat > 2.2 * strength and d2({ x = cx, y = cy }, rx, ry) > 36 then
    send(army, rx, ry, false)
    return
  end
  -- Everybody at the one nearest to all of them, the weakest first among equals.
  local target, best = nil, 1e9
  for _, e in ipairs(near) do
    local score = d2(e, cx, cy) + e.hp * 0.05
    if score < best then target, best = e, score end
  end
  local far = {}
  local strike = {}
  for _, u in ipairs(army) do
    if d2(u, target.x, target.y) < 196 then strike[#strike + 1] = u else far[#far + 1] = u end
  end
  if #strike > 0 then ctx:attack_units(ids(strike), target.id) end
  send(far, target.x, target.y, true)
  return
end

if mode == "attack" and gx then
  local b = ctx:enemy_buildings()
  local house, best = nil, 1e9
  for _, e in ipairs(b) do
    local d = d2(e, cx, cy)
    if d < best then house, best = e, d end
  end
  if house and best < 100 then ctx:attack_units(ids(army), house.id) else send(army, gx, gy, true) end
else
  local idle = {}
  for _, u in ipairs(army) do if u.idle and d2(u, rx, ry) > 25 then idle[#idle + 1] = u end end
  send(idle, rx, ry, true)
end
