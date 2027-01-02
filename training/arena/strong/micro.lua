-- @name: micro
-- @events: on_tick
-- @interval: 3
-- Intent: shared combat lieutenant. Engaged units focus the enemy that dies
-- fastest, faster ranged units step away from slower melee, and units fire
-- their proven combat abilities. Units with no enemy near are left to the plan.

local ENGAGE = 3 -- tiles beyond weapon range at which a unit counts as engaged

-- Caster-centred area abilities and their radius.
local SELF_AOE = {
    DisgustMortar = 2, DissonantScreech = 4, ContagiousYawning = 3,
    Disoriented = 3, SonicSpit = 3,
}
-- Targeted abilities and their cast range.
local TARGETED = { SonicBarrage = 7, DeathOmen = 10 }
-- Self buffs cast as soon as an enemy is in reach.
local SELF_BUFF = { Inflate = true }
-- Auras that should simply be on.
local AURA_ON = { HarmonicResonance = true }

local WORKER = { Pawdler = true, Nibblet = true, Delver = true,
    MurderScrounger = true, Scrounger = true, Ponderer = true }

local mine = ctx:my_units()
local enemies = ctx:enemy_units()
if not mine or not enemies or #enemies == 0 then return end

local function d2(a, b)
    local dx, dy = a.x - b.x, a.y - b.y
    return dx * dx + dy * dy
end

for _, u in ipairs(mine) do
    if not WORKER[u.kind] then
        local reach = u.range + ENGAGE
        local range2 = (u.range + 0.5) * (u.range + 0.5)
        local best, best_score = nil, nil
        local nearest, nearest_d = nil, nil
        local close_melee, crowd = nil, 0
        for _, e in ipairs(ctx:enemies_in_range(u.x, u.y, reach) or {}) do
            local d = d2(u, e)
            if not nearest_d or d < nearest_d then nearest, nearest_d = e, d end
            if d <= 4 then crowd = crowd + 1 end
            if d <= 2.25 and e.attack_type == "Melee" then close_melee = e end
            if d <= range2 then
                -- Hits to kill, ties broken by the enemy's damage output.
                local score = math.ceil(e.hp / math.max(u.damage, 1)) * 100
                    - e.damage * 10 / math.max(e.attack_speed, 1)
                if not best_score or score < best_score then best, best_score = e, score end
            end
        end

        if nearest then
            local cast = false
            for _, ab in ipairs(u.abilities or {}) do
                if ab.ready and not cast then
                    local r = SELF_AOE[ab.id]
                    if r and crowd >= 2 and nearest_d <= r * r then
                        ctx:ability(u.id, ab.slot, "self"); cast = true
                    elseif SELF_BUFF[ab.id] then
                        ctx:ability(u.id, ab.slot, "self"); cast = true
                    elseif TARGETED[ab.id] and nearest_d <= TARGETED[ab.id] ^ 2 then
                        ctx:ability(u.id, ab.slot, "position", nearest.x, nearest.y); cast = true
                    elseif AURA_ON[ab.id] then
                        local key = "aura_" .. u.id
                        if not ctx:blackboard_get(key) then
                            ctx:ability(u.id, ab.slot, "self"); cast = true
                            ctx:blackboard_set(key, true)
                        end
                    end
                end
            end

            if u.attack_type == "Ranged" and close_melee and u.speed > close_melee.speed
                and u.range >= 3 then
                -- Step straight away from the melee unit, back toward range.
                local dx, dy = u.x - close_melee.x, u.y - close_melee.y
                if dx == 0 and dy == 0 then dx = 1 end
                local len = math.sqrt(dx * dx + dy * dy)
                ctx:move_units({u.id}, math.floor(u.x + dx / len * 2 + 0.5),
                    math.floor(u.y + dy / len * 2 + 0.5))
            elseif best then
                ctx:attack_units({u.id}, best.id)
            else
                ctx:attack_units({u.id}, nearest.id)
            end
        end
    end
end
