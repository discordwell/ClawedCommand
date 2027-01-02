-- Runs the base: workers on food and chips, room in time, houses, towers, and
-- fighters one after the other. SIDE (your army's kinds) is put before this.
-- Flags, set with ctx:blackboard_set from a command:
--   workers   how many workers (14)      chips     how many of them on chips (2)
--   barracks  how many barracks (2)      towers    how many towers (3)
--   train     fighters in turn, such as "Hisser,Hisser,Chonk"
--   save      food and chips to leave alone for your own orders (0)
local function flag(name, default)
  local v = ctx:blackboard_get(name)
  if type(default) == "number" and type(v) == "string" then v = tonumber(v) end
  if v == nil or (default ~= nil and type(v) ~= type(default)) then return default end
  return v
end

local r = ctx:resources()
local food, chips = r.food - flag("save", 0), r.gpu_cores - flag("save", 0)
local workers = ctx:my_units(SIDE.worker)
if #workers == 0 then return end

local fighters = math.max(0, ctx:count_units() - #workers)
local count, rising, home = {}, {}, nil
local houses = ctx:my_buildings()
for _, b in ipairs(houses) do
  count[b.kind] = (count[b.kind] or 0) + 1
  if b.under_construction then rising[b.kind] = true end
  if b.kind == SIDE.hq then home = b end
end
if not home then home = houses[1] end
if not home then return end

-- Who stands about fetches what is short.
local on_chips = {}
for id in string.gmatch(flag("chip_workers", ""), "%d+") do on_chips[tonumber(id)] = true end
local alive, n_chips = {}, 0
for _, w in ipairs(workers) do
  if on_chips[w.id] then n_chips = n_chips + 1; alive[#alive + 1] = w.id end
end
local want_chips = (#workers >= 7) and flag("chips", 2) or 0
for _, w in ipairs(workers) do
  if w.idle or (n_chips < want_chips and w.gathering and not on_chips[w.id]) then
    local kind = "Food"
    if on_chips[w.id] then
      kind = "GpuCores"
    elseif n_chips < want_chips then
      kind = "GpuCores"
      n_chips = n_chips + 1
      alive[#alive + 1] = w.id
    end
    local heap = ctx:nearest_deposit(home.x, home.y, kind) or ctx:nearest_deposit(w.x, w.y, "Food")
    if heap then ctx:gather({ w.id }, heap.id) end
  end
end
ctx:blackboard_set("chip_workers", table.concat(alive, ","))

-- A free spot near home, towards the middle of the map, where nobody fetches.
local function spot(near)
  local w, h = ctx:map_size()
  local best, far = nil, 1e9
  for dx = -7, 7 do
    for dy = -7, 7 do
      local x, y = near.x + dx, near.y + dy
      local free = math.max(math.abs(dx), math.abs(dy)) >= 3 and ctx:is_passable(x, y)
      for _, b in ipairs(houses) do
        if math.abs(b.x - x) < 2 and math.abs(b.y - y) < 2 then free = false end
      end
      if free then
        local d = (x - w / 2) ^ 2 + (y - h / 2) ^ 2 + 3 * (dx * dx + dy * dy)
        if d < far then best, far = { x = x, y = y }, d end
      end
    end
  end
  return best
end
local function build(kind, cost, cost_chips)
  local last = ctx:blackboard_get("built_" .. kind) or -999
  if rising[kind] or ctx:tick() - last < 120 then return true end
  if food < cost or chips < (cost_chips or 0) then return false end
  local at = spot(home)
  local who = at and ctx:nearest_ally(at.x, at.y, SIDE.worker)
  if not who then return true end
  ctx:build(who.id, kind, at.x, at.y)
  ctx:blackboard_set("built_" .. kind, ctx:tick())
  food, chips = food - cost, chips - (cost_chips or 0)
  return true
end

local barracks = count[SIDE.barracks] or 0
local room = r.supply_cap - r.supply
if barracks > 0 and room <= 3 + 2 * barracks and r.supply_cap < 100 then
  if not build(SIDE.supply, COST[SIDE.supply][1]) and room <= 1 then return end
end
if barracks == 0 and #workers >= 5 then
  if not build(SIDE.barracks, COST[SIDE.barracks][1]) then return end
end

if barracks > 0 and #workers >= 7 and (count[SIDE.tower] or 0) == 0 then
  if not build(SIDE.tower, COST[SIDE.tower][1], COST[SIDE.tower][2]) then return end
end

-- One after the other, so that nobody waits with the food of two.
local turn = ctx:blackboard_get("turn") or 1
local list = {}
for kind in string.gmatch(flag("train", table.concat(SIDE.fighters, ",")), "%a+") do list[#list + 1] = kind end
for _, b in ipairs(houses) do
  if not b.producing and not b.under_construction then
    if b.kind == SIDE.hq and #workers < math.min(flag("workers", 14), 9 + 2 * math.max(0, fighters - 2)) and food >= COST[SIDE.worker][1] then
      ctx:train(b.id, SIDE.worker)
      food = food - COST[SIDE.worker][1]
    elseif b.kind == SIDE.barracks and #list > 0 then
      local kind = list[(turn - 1) % #list + 1]
      local cost = COST[kind]
      if cost and food >= cost[1] and chips >= cost[2] then
        ctx:train(b.id, kind)
        food, chips = food - cost[1], chips - cost[2]
        turn = turn + 1
      elseif cost and chips < cost[2] then
        turn = turn + 1
      end
    end
  end
end
ctx:blackboard_set("turn", turn)

if #workers >= 7 and (count[SIDE.tower] or 0) < flag("towers", 3) then
  build(SIDE.tower, COST[SIDE.tower][1], COST[SIDE.tower][2])
elseif #workers >= 10 and barracks < flag("barracks", 2) then
  build(SIDE.barracks, COST[SIDE.barracks][1])
end
