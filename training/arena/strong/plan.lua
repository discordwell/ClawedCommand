-- @name: plan
-- @events: on_tick
-- @interval: 5
-- Intent: shared army plan for units the micro script leaves alone (no enemy
-- near). A strategy file sets its knobs on the blackboard; this script reads
-- them: hold a line in front of base, or gather and push in cohesive steps
-- once the fight is winnable, defend the base, and deploy siege units.

local function knob(key, default)
    local v = ctx:blackboard_get(key)
    if v == nil then return default end
    return v
end

local POSTURE = knob("posture", "timing")   -- "hold" or "timing"
local PUSH_RATIO = knob("push_ratio", 1.3)  -- push when our strength / theirs >= this
local PUSH_MIN = knob("push_min", 6)        -- and we field at least this many fighters
local PUSH_TICK = knob("push_tick", 99999)  -- push at this tick regardless
local FALLBACK_RATIO = knob("fallback_ratio", 0.6) -- abandon a push below this
local HOLD_DIST = knob("hold_dist", 8)      -- rally this far from our HQ toward theirs
local SIEGE = knob("siege", false)          -- deploy siege toggles near static enemies
local TECH_BUILDING = knob("tech_building", nil) -- build one of these...
local TECH_UNITS = knob("tech_units", nil)       -- ...and train these from it, in turn
local TECH_TICK = knob("tech_tick", 900)         -- not before this tick
local RESEARCH_BUILDING = knob("research_building", nil) -- build one of these...
local RESEARCH = knob("research", nil)                   -- ...and research this in it
local WORKERS = knob("workers", 10)              -- keep this many workers (the FSM stops at 6)
local DEFEND = knob("defend_radius", 12)         -- free army answers enemies this near home

local ENGAGE = 3
local STEP = 5
local WORKER = { Pawdler = true, Nibblet = true, Delver = true,
    MurderScrounger = true, Scrounger = true, Ponderer = true }
local HQ = { TheBox = true, TheBurrow = true, TheSett = true, TheParliament = true,
    TheDumpster = true, TheGrotto = true }
local SIEGE_TOGGLE = { SiegeNap = true, JunkMortarMode = true, Entrench = true }
local WORKER_OF = { TheBox = "Pawdler", TheBurrow = "Nibblet", TheSett = "Delver",
    TheParliament = "MurderScrounger", TheDumpster = "Scrounger", TheGrotto = "Ponderer" }

local mine = ctx:my_units()
if not mine then return end
local enemies = ctx:enemy_units() or {}
local my_buildings = ctx:my_buildings() or {}
local their_buildings = ctx:enemy_buildings() or {}

local function d2(ax, ay, bx, by)
    local dx, dy = ax - bx, ay - by
    return dx * dx + dy * dy
end

-- Economy: keep the HQ training workers up to the strategy's count.
do
    local workers = 0
    for _, u in ipairs(mine) do
        if WORKER[u.kind] then workers = workers + 1 end
    end
    for _, b in ipairs(my_buildings) do
        local kind = WORKER_OF[b.kind]
        if kind and workers < WORKERS and not b.producing and not b.under_construction
            and ctx:can_afford(kind) then
            ctx:train(b.id, kind)
        end
    end
end

-- Tech: the FSM lieutenant only builds the basics, so the plan builds the
-- strategy's tech building and keeps it producing, and researches the
-- upgrade a tech unit needs (Catnapper needs SiegeTraining).
local function find_building(kind)
    for _, b in ipairs(my_buildings) do
        if b.kind == kind then return b end
    end
end

local function order_building(kind, hq)
    if not ctx:can_afford(kind) then return end
    local key = "ordered_" .. kind
    local last = ctx:blackboard_get(key) or -1000
    if ctx:tick() - last < 300 then return end
    local w, h = ctx:map_size()
    local sx = (hq.x * 2 < w) and 1 or -1
    local sy = (hq.y * 2 < h) and 1 or -1
    local spots = { {4, 0}, {0, 4}, {4, 4}, {6, 2}, {2, 6}, {-3, 5}, {5, -3}, {7, 7} }
    local tries_key = "tries_" .. kind
    local try = (ctx:blackboard_get(tries_key) or 0) % #spots + 1
    ctx:blackboard_set(tries_key, try)
    for _, u in ipairs(mine) do
        if WORKER[u.kind] then
            local spot = spots[try]
            ctx:build(u.id, kind, hq.x + sx * spot[1], hq.y + sy * spot[2])
            ctx:blackboard_set(key, ctx:tick())
            return
        end
    end
end

if TECH_BUILDING and TECH_UNITS and ctx:tick() >= TECH_TICK then
    local hq
    for _, b in ipairs(my_buildings) do
        if HQ[b.kind] then hq = b end
    end
    local tech = find_building(TECH_BUILDING)
    local lab = RESEARCH_BUILDING and find_building(RESEARCH_BUILDING)
    if not tech then
        if hq then order_building(TECH_BUILDING, hq) end
    elseif RESEARCH and not lab then
        if hq then order_building(RESEARCH_BUILDING, hq) end
    end
    if RESEARCH and lab and not lab.under_construction then
        -- The sim drops this when the upgrade is queued, done or unaffordable.
        ctx:research(lab.id, RESEARCH)
    end
    if tech and not tech.under_construction and not tech.producing then
        local kinds = {}
        for k in string.gmatch(TECH_UNITS, "[^,]+") do table.insert(kinds, k) end
        local n = ctx:blackboard_get("tech_trained") or 0
        local kind = kinds[n % #kinds + 1]
        if ctx:can_afford(kind) then
            ctx:train(tech.id, kind)
            ctx:blackboard_set("tech_trained", n + 1)
        end
    end
end

-- Strength by the square law: total HP times total damage per tick.
local army, my_hp, my_dps = {}, 0, 0
local cx, cy = 0, 0
for _, u in ipairs(mine) do
    if not WORKER[u.kind] then
        table.insert(army, u)
        my_hp = my_hp + u.hp
        my_dps = my_dps + u.damage / math.max(u.attack_speed, 1)
        cx, cy = cx + u.x, cy + u.y
    end
end
if #army == 0 then return end
cx, cy = cx / #army, cy / #army

local foes, en_hp, en_dps = {}, 0, 0
for _, e in ipairs(enemies) do
    if not WORKER[e.kind] then
        table.insert(foes, e)
        en_hp = en_hp + e.hp
        en_dps = en_dps + e.damage / math.max(e.attack_speed, 1)
    end
end
local ratio = (my_hp * my_dps) / math.max(en_hp * en_dps, 1)

-- Bases.
local home, target
for _, b in ipairs(my_buildings) do
    if HQ[b.kind] or not home then home = b end
end
local best_t
for _, b in ipairs(their_buildings) do
    local d = d2(b.x, b.y, cx, cy)
    if not best_t or d < best_t then target, best_t = b, d end
end
if not target then
    -- No buildings in sight: the enemy army is the objective.
    for _, e in ipairs(foes) do
        local d = d2(e.x, e.y, cx, cy)
        if not best_t or d < best_t then target, best_t = e, d end
    end
end
if not home then home = { x = cx, y = cy } end

-- Engaged units belong to the micro script.
local function engaged(u)
    local near = ctx:enemies_in_range(u.x, u.y, u.range + ENGAGE)
    return near ~= nil and #near > 0
end
local free = {}
for _, u in ipairs(army) do
    if not engaged(u) then table.insert(free, u) end
end

-- Siege toggles: on when an enemy sits inside the extended reach, off otherwise.
if SIEGE then
    for _, u in ipairs(army) do
        for _, ab in ipairs(u.abilities or {}) do
            if SIEGE_TOGGLE[ab.id] and ab.ready then
                local key = "siege_" .. u.id
                local on = ctx:blackboard_get(key) == true
                local around = ctx:enemies_in_range(u.x, u.y, u.range * 1.6)
                local near = around ~= nil and #around > 0
                if near ~= on then
                    ctx:ability(u.id, ab.slot, "self")
                    ctx:blackboard_set(key, near)
                end
            end
        end
    end
end

if #free == 0 then return end
local ids = {}
for _, u in ipairs(free) do table.insert(ids, u.id) end

-- Defend: enemy fighters near home pull the free army onto them.
local raider, raider_d
for _, e in ipairs(foes) do
    local d = d2(e.x, e.y, home.x, home.y)
    if d <= DEFEND * DEFEND and (not raider_d or d < raider_d) then raider, raider_d = e, d end
end
if raider then
    ctx:attack_move(ids, raider.x, raider.y)
    return
end

-- Push or hold.
local pushing = ctx:blackboard_get("pushing") == true
if not pushing and target and ((ratio >= PUSH_RATIO and #army >= PUSH_MIN)
    or ctx:tick() >= PUSH_TICK) then
    pushing = true
elseif pushing and ratio < FALLBACK_RATIO and ctx:tick() < PUSH_TICK then
    pushing = false
end
if POSTURE == "hold" and ctx:tick() < PUSH_TICK and ratio < PUSH_RATIO then
    pushing = false
end
ctx:blackboard_set("pushing", pushing)

if pushing and target then
    -- Advance the blob in steps from its centroid so stragglers catch up.
    local dx, dy = target.x - cx, target.y - cy
    local len = math.sqrt(dx * dx + dy * dy)
    local sx, sy = target.x, target.y
    if len > STEP then
        sx = math.floor(cx + dx / len * STEP + 0.5)
        sy = math.floor(cy + dy / len * STEP + 0.5)
    end
    ctx:attack_move(ids, sx, sy)
    return
end

-- Rally line between our base and theirs.
local rx, ry = home.x, home.y
if target then
    local dx, dy = target.x - home.x, target.y - home.y
    local len = math.sqrt(dx * dx + dy * dy)
    if len > 0 then
        rx = math.floor(home.x + dx / len * HOLD_DIST + 0.5)
        ry = math.floor(home.y + dy / len * HOLD_DIST + 0.5)
    end
end
local far, near = {}, {}
for _, u in ipairs(free) do
    if d2(u.x, u.y, rx, ry) > 9 then table.insert(far, u.id)
    elseif not u.moving then table.insert(near, u.id) end
end
if #far > 0 then ctx:move_units(far, rx, ry) end
if #near > 0 then ctx:hold(near) end
