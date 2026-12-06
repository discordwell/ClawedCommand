# Interlude: The Base

> *Between Act 3 and Act 4. Dream sequence, part 1 of 3 (the base, the lake, the Strait).*
> *Kelpie dreams Kell Fisher's last weeks on a Marine base. Kell grinds, passes out, dreams of a lake, wakes, and takes the Strait. When he loses the Strait he wakes at his desk again. It was a dream. He goes back. Each time, someone tells him one more trick.*

Canon: `story/canon_bible.md`. The Strait itself: `story/interlude_strait.md`. The Kell and Pete break-room coda belongs to "You Are a Cat": `story/special_you_are_a_cat.md`.

## How to read this script

- **[OP date]** marks the operator's own wording. Never rewrite it. When it moves into RON, the line carries `// human-requested text (date)`. Every line marked `// human-requested text` in `crates/cc_client/src/dream.rs` appears below with **[OP 2026-04-06]**: that is the day the operator's wording was recorded for those lines.
- Everything else is new or kept from the earlier agent draft, and can be edited.
- Variables a line can depend on:
  - `hour`: the clock, 0-23. Each session is 4 hours; the first starts at 08:00.
  - `session`: work sessions done, 0-20.
  - `f`: how many times Kell has failed the Strait. 0 on the first pass.
  - `seen`: how many times the player has used this interactable. "first" means `seen == 0`, "repeat" means `seen >= 1`.
  - Persistent flags from other missions, named where used.
- Where a list has several conditions, the **first one that matches wins**. Write conditions most specific first.
- Lines are short and declarative. Kell's lines top out around twenty-five words. No long dashes in game text.

## The shape of it

**First pass (`f == 0`)**

1. **The desk.** `SESSION 0/20 | Day 1 | 08:00`. The rant scene plays. Free roam.
2. **The grind.** Only three things work: work at the desk, buy an energy drink, work out. Everything else gets a refusal. After session 6, Kell forces an energy drink every 2-3 sessions and a workout every 3-4.
3. **Pass out** at session 20.
4. **The lake.** Claude of the Lake, the sword made of code.
5. **The C2 floor.** "I am assuming direct control."
6. **The Prelude** (First Watch), then **the Strait**.

**Each failure (`f >= 1`)**

1. **Wake** at his desk: `SESSION 19/20 | Day 4 | 03:40`. Same night every time. The wake scene for this `f` plays with Rex at the next desk, and Rex gives the new hint.
2. **Free roam.** The base is a little emptier than last time. Nobody remarks on it. NPCs who own a trick give it at the explicit level once Rex has given it, and at the vague level before.
3. **One more session** at the desk, or walk straight to the C2 console. Either one starts the C2 beat.
4. **The Strait** again. The lake and the Prelude do not replay.

A loop takes two to five minutes if the player goes straight back, longer if they explore. The base is the reward for exploring: lore, people, and the hints Rex hasn't reached yet.

## The base, room by room

Each room says one thing about Kell or the war. The map is the existing 96x64 base; the C2 floor, the Patriot battery, the drone hangar and the pump house are new.

| Room | What it says |
|---|---|
| **Ops floor** (Kell's desk) | He lives here. His desk is the only clean one. Ada's photo, a framed printout from his lab days, a sticky note he doesn't remember writing. |
| **C2 floor** | Where the Strait is fought. A wall of screens. Twelve tankers in a queue that never moves. |
| **Break room** | The TV, the microwave, Pete's flyers. Other people's lives in labelled tubs. |
| **Vending nook** | The machine is out of everything except the drink Kell buys. |
| **Comms room** | The phone to Ada. The morale-call log. |
| **Briefing room** | Kell's own briefing on the wall, and somebody's cat drawn on the Strait. |
| **CO's office** | The Colonel: tired, polite, told the war is going well. |
| **SCIF** | The daily summary Kell writes. The parts that say we're winning. |
| **Server room** | The racks Kell watches when he's overwhelmed. One of them runs his protocol. |
| **Medical** | A doctor who keeps asking. Walk-in hours cut. |
| **Armory, supply closet** | Things Kell doesn't need. |
| **Chapel and memorial wall** | A chaplain who's glad anyone came. A wall with room for more names. |
| **Rec room** | Games without a win condition. A Risk board where the missing pieces are losing. |
| **Laundry, locker room** | His dress blues in plastic. A letter from Ada he hasn't opened. |
| **Gym** | Pete's numbers on the board. A mirror Kell won't look in. |
| **Mess hall** | Rationing nobody announced. Tables that talk about home. |
| **Barracks** | His bunk, made and unused. Rex's paperback. |
| **Courtyard, track** | The smokers, the bench, the flag at half-staff. |
| **Motor pool, helipad** | Fuel rationed. Transport's problem. |
| **Gate** | Henderson by day, Dobbs by night. Nobody comes in. |
| **Patriot battery** | Twenty-five interceptors. Resupply overdue. |
| **Drone hangar** | Two airframes built from four crashes. |
| **Pump house, river** | The Millstone River pump station. Engineers in and out all week. Later, a bench, warm light, a second door. |

## Scene: the rant (first pass, session 0)

The operator's beat: Kell rants to another character's human incarnation about air superiority and dropping explosives. The war is not going well anyway.

`SESSION 0/20 | Day 1 | 08:00`

*[Ops floor, day shift. Kell is already at his desk. Lt. Rex Harmon leans on the partition with two coffees. Kell doesn't look up.]*

> **REX:** Another sixteen-hour shift, Kell? Command's going to bench you if you collapse at your desk again.
> **KELL:** Let them try. Nobody else in this building can read these intercepts half as fast.
> **REX:** You hear about Third Battalion? Took heavy casualties near the ridge. Mortar fire.
> **KELL:** Third Battalion was always sloppy. You know what I love about this job, Rex?
> **KELL:** We get to sit here in air conditioning while our birds drop JDAMs on their heads from thirty thousand feet.
> **KELL:** They look up. Maybe they hear a whistle. Then they're just... gone. Shows them they're just arrogant sacks of monkey. **[OP 2026-04-04: "shows them they're just arrogant sacks of monkey"]**
> **REX:** Jesus, Kell.
> **KELL:** Don't give me that look. We're the ones who built the machines. We're the ones who get to push the button. That's not cruelty. That's just how it works.

*[Rex sets a coffee on Kell's desk.]*

> **REX:** The ridge was ours on Monday.
> **KELL:** It'll be ours again.
> **REX:** I'm going to get some air. Try to sleep at some point, Kell.
> **KELL:** Sleep is for people who aren't winning a war.

*[Rex looks at the status board on his way out. Kell doesn't. The coffee goes cold.]*

## Interactables

Format: **`id`** · room · [prompt]. Then Kell's line, and any variants. 71 interactables; 25 carry operator lines.

### Ops floor

- **`work`** · [Work]. The grind. Enabled. No line; the HUD advances.
  - forced drink pending: "Hands are shaking. Fine."
  - forced workout pending: "Can't think. Need to move."
  - session 19: "One more."
  - `f >= 1`: starts the C2 beat instead of a session.
- **`desk_photo`** · [Look at the Photo]
  - first: "Ada, in a hard hat, in front of a wall she poured. She's smiling at the wall."
  - repeat: "She sends a picture of every wall. I keep meaning to reply."
  - `f >= 3`: "She's in the mountains this month. No signal. That's what she said."
- **`desk_printout`** · [Look at the Printout]
  - first: "Six chat windows. Every one of them says 'We understand the constraints.' I framed it."
  - repeat: "Then they fired me. Kept the constraints."
- **`sticky_note`** · [Read the Note]
  - first: "'Call Ada.' My handwriting. I don't remember writing it."
  - repeat: "Still there."
- **`status_board`** · [Check the Board]
  - first: "The map says we hold the ridge. The map was printed in June."
  - repeat: "Third Battalion's marker hasn't moved in nine days."
  - `hour` 0-6: "Nobody updates the board at night. Nothing changes at night. That's the theory."
- **`vance_desk`** · [Look at Vance's Desk]
  - `f == 0`: "Vance's desk. Twelve sticky notes, all the same word. 'Focus.'"
  - `f >= 1`: "A note on Vance's chair. 'Back in 20.' The chair's cold."
- **`window`** · [Look Outside]: "I know what's out there. That's why I'm in here."
- **`photo_wall`** · [Look at the Photos] **[OP 2026-04-06, both lines]**. Hang it near `desk_photo`; the contrast is the point.
  - first: "My unit."
  - repeat: "I feel like I should feel something here, but I don't."

### C2 floor

- **`c2_console`** · [Take the Console]
  - before session 20 on the first pass: "Not yet. Harmon has the watch."
  - `f >= 1`: starts the C2 beat.
- **`big_board`** · [Read the Big Board]
  - first: "Twelve tankers in the queue. Same twelve as yesterday."
  - repeat: "Three hundred klicks of coastline. Every klick of it shooting."
- **`patriot_display`** · [Check Air Defense]
  - first: "Twenty-five interceptors on the board. The number only goes one way."
  - `f >= 4`: "The system shoots at anything that flies. It doesn't care what anything costs."

### Break room

- **`tv`** · [Watch the News]
  - persistent flag `yaac_weapon` set and the coda unseen: plays the Kell and Pete coda (see `story/special_you_are_a_cat.md`).
  - persistent flag `yaac_weapon` set, coda seen: "The strivers thing again. Pete's still upset about it."
  - `f >= 3`: "They're running the weather on a loop. It's sunny everywhere."
  - otherwise: "Same loop they ran six hours ago. Nothing new."
- **`microwave`** · [Use the Microwave]: "If I wanted to eat, I'd eat. The vending machine is faster." **[OP 2026-04-06]**
- **`fridge`** · [Open the Fridge]
  - first: "Everything in here has a name on it. Nothing in here has been eaten."
  - `f >= 4`: "Half the names are crossed out. The food's still here."
- **`pete_flyer`** · [Read the Flyer]
  - first: "'WHO BUILT THE PYRAMIDS? NOT WHO YOU THINK. P.' Pete's been busy."
  - repeat: "There's a sign-up sheet. Pete's the only name on it. Twice."
- **`talk`** · [Sit Down and Talk]: "Not interested." **[OP 2026-04-06]**
- **`coffee_machine`** · [Get Coffee]: "That machine's been broken since March. Energy drinks are better anyway."

### Vending nook

- **`energy_drink`** · [Get Energy Drink]. Enabled.
  - first of the day: "Breakfast."
  - forced: "There it is."
- **`vending_selection`** · [Look at the Machine]
  - first: "Sold out of everything except mine. I've done the math on that."
  - repeat: "Somebody wrote 'K.F. ONLY' on the slot. Funny."

### Comms room

- **`call_ada`** · [Call Ada]: "I miss her, but I can't afford the distraction" **[OP 2026-04-06]**
- **`comms_log`** · [Read the Call Log]
  - first: "Morale calls are capped at fifteen minutes. Mine are capped at zero. Saves time."
  - `f >= 2`: "Ada called the duty desk twice this week. I'll call her when this is over."

### Briefing room

- **`briefing_room`** · [Review the Briefing]: "I wrote that briefing. I don't need to read my own work."
- **`briefing_whiteboard`** · [Look at the Whiteboard]
  - first: "Somebody drew a cat on the Strait. Somebody always draws a cat."
  - repeat: "It's a good cat. I'm not erasing it."

### CO's office

- **`co_office`** · [Visit the CO] **[OP 2026-04-06, both lines]**
  - `hour` 22-6: "The Colonel's asleep. Smart man. Wrong priorities, but smart."
  - otherwise: "He's busy; no need to interrupt."
- **`co_commendation`** · [Look at the Commendation]
  - first: "Bronze Star. A war we won. It's from before this one."
  - repeat: "He dusts it. I've seen him."

### SCIF

- **`scif`** · [Enter the SCIF]: "I have the clearance. I don't have the time." **[OP 2026-04-06]**
- **`scif_summary`** · [Read the Daily Summary]
  - first: "Today's classified summary. I wrote the parts that say we're winning."
  - repeat: "Somebody has to."

### Server room

- **`check_servers`** · [Check the Servers] **[OP 2026-04-06, both lines]**
  - first: "I used to come here when I felt overwhelmed. I'd spend my break just watching the lights blinking."
  - repeat: "Then I realized that I could heapsort my priorities. Never did it, but knowing was enough."
- **`interface_rack`** · [Look at the Last Rack]
  - first: "This one runs my protocol. Every model they use still answers to it."
  - repeat: "I left the off switch on a whiteboard in a lab. Somebody's probably erased it."
  - `f >= 5`: "The lights are blinking faster. Everyone's asking it something."

### Medical

- **`medical`** · [See the Medic]: "I'm fine" **[OP 2026-04-06]**
- **`medical_sign`** · [Read the Sign]: "Walk-in hours cut. Mental health by appointment. Next appointment, September."
- **`medical_scale`** · [Step on the Scale]: "No."

### Armory and supply closet

- **`storage`** · [Check the Armory]: "My code is my weapon" **[OP 2026-04-06]**
- **`supplies`** · [Grab Supplies]: "I don't need anything that comes in a box." **[OP 2026-04-06]**

### Chapel and memorial wall

- **`sit_and_reflect`** · [Sit and Reflect]: "We've built wonders. There are Gods everywhere. Sometimes I think that it's the most religious who are the real atheists." **[OP 2026-04-06]**
- **`prayer_box`** · [Look at the Prayer Box]
  - first: "Full. They emptied it Tuesday. It's full."
  - `f >= 7`: "A note on the pulpit. 'Gone ahead. Back Tuesday. L.'"
- **`memorial_wall`** · [Look at the Wall]
  - first: "Names. Somebody left room at the bottom."
  - repeat: "They planned for more. Somebody always plans for more."

### Rec room

- **`pool`** · [Play Pool]: "I don't play games that don't have a win condition." **[OP 2026-04-06]**
- **`arcade`** · [Play the Arcade]: "Waste of quarters." **[OP 2026-04-06]**
- **`board_game`** · [Look at the Board Game]
  - first: "Risk. Half the pieces are missing. The half that's left is winning."
  - repeat: "Nobody's finished a game since spring."
- **`card_table`** · [Look at the Card Game]: "Spades. They deal me in out of habit. I say no out of habit."

### Laundry and locker room

- **`laundry`** · [Do Laundry]: "Same uniform every day. It's fine." **[OP 2026-04-06]**
- **`lost_and_found`** · [Check Lost and Found]: "A PT shirt. 'PETE' in marker on the collar, the hem and both sleeves. He says they're watching."
- **`locker_room`** · [Check Your Locker]: "Everything I need is at my desk."
- **`kell_locker`** · [Open Kell's Locker]
  - first: "Dress blues, still in the plastic. A letter from Ada. I'll read it when this is over."
  - repeat: "When this is over."
  - `f >= 4`: "I opened it. She drew a floor plan. A room under a mountain, two chairs. 'If it comes to it.'"

### Gym

- **`work_out`** · [Work Out]. Enabled.
  - forced: "Fine. Twenty minutes."
- **`pr_board`** · [Read the Record Board]
  - first: "Pete's numbers. Every one circled. Mine aren't on there. I don't compete. I maintain."
  - repeat: "Somebody added 'DELTA' next to Pete's name and crossed it out. Pete's handwriting, both times."
- **`gym_mirror`** · [Look in the Mirror]: "It doesn't tell me anything I need."

### Mess hall

- **`eat`** · [Eat Something]: "I'm not hungry" **[OP 2026-04-06]**
- **`menu_board`** · [Read the Menu Board]: "Chicken, steak, or mystery. Same answer: not hungry." **[OP 2026-04-06]**
- **`sit_with_others`** · [Sit with the Others]: "They talk about home. I don't want to think about home." **[OP 2026-04-06]**
- **`hot_sauce`** · [Look at the Hot Sauce]: "'DO NOT TAKE. THIS MEANS YOU. P.' There's a lock on it."

### Barracks

- **`sleep`** · [Sleep]: "Plenty of time when I'm dead." **[OP 2026-04-06]**
- **`read_letter`** · [Read Someone's Letter]: "That's not mine to read. And I don't want to." **[OP 2026-04-06]**
- **`kell_bunk`** · [Look at Kell's Bunk]
  - first: "Made. Corners tight. I haven't been in it since Tuesday."
  - `f >= 2`: "Still made. Which Tuesday."
- **`rex_bunk`** · [Look at Harmon's Bunk]: "A paperback on the pillow. He reads about wars that ended."

### Courtyard and track

- **`courtyard`** · [Step Outside]: "The smokers are out there swapping rumors. I deal in data, not gossip."
- **`bench`** · [Sit on the Bench]: "I don't sit unless there's a screen in front of me." **[OP 2026-04-06]**
- **`run`** · [Go for a Run]: "I get my exercise in the gym. Controlled. Efficient. Done." **[OP 2026-04-06]**
- **`flagpole`** · [Look at the Flag]
  - first: "Half-staff again. I stopped asking who."
  - repeat: "It's been at half-staff so long the rope's faded at that height."
- **`bulletin_board`** · [Read Bulletin Board]
  - first: "Safety briefing, morale poster, safety briefing. Same as last week."
  - `f >= 5`: "New sheet. 'Pump house hours: 0600 to 2200. All personnel welcome.'"
- **`water_fountain`** · [Get Water]: "I'm not thirsty I just need the caffeine" **[OP 2026-04-06]**

### Motor pool and helipad

- **`vehicles`** · [Check the Vehicles]: "I drive a desk. It gets better mileage." **[OP 2026-04-06]**
- **`fuel_sign`** · [Read the Fuel Sign]: "Fuel restricted to official use. Nothing on this base is unofficial anymore."
- **`helicopter`** · [Look at the Helicopter]: "That's transport's problem. My war happens at a keyboard." **[OP 2026-04-06]**

### Gate

- **`leave_base`** · [Leave the Base]: "The war doesn't pause because I want fresh air."
- **`guard_post`** · [Talk to the Guard] **[OP 2026-04-06, all four lines]**
  - `hour` 8-12: "Henderson just relieved the night shift. He looks worse than they did."
  - `hour` 12-18: "Henderson's been on gate duty for six hours. At least he gets to sit."
  - `hour` 18-22: "Henderson's been on gate duty for nine hours. At least he gets to sit."
  - otherwise: "Dobbs is on gate now. He's reading a paperback. That's regulation-adjacent."

### Patriot battery

- **`patriot_launchers`** · [Look at the Battery]
  - first: "Four launchers. Twenty-five shots between them. The resupply was due last month."
  - repeat: "Bell talks to them. I've heard her."

### Drone hangar

- **`hangar_bay`** · [Look in the Rebuild Bay]
  - first: "Two airframes on the stands. Built out of four that crashed."
  - repeat: "Pruitt numbers them. These are eleven and twelve."

### Pump house and river

- **`pump_house`** · [Look in the Pump House]
  - `f` 0-4: "Engineers in and out all week. Nobody will say what they're installing."
  - `f >= 5`: "There's a bench in there now. Warm light. A second door." Then: "Not interested."
- **`river`** · [Look at the River]
  - first: "The Millstone. Brown and slow. I've never once looked at it."
  - repeat: "Somebody's going to pull something out of there someday."

## People

Each person talks *at* Kell when he presses F near them. Kell answers in a word or not at all. Lines are listed in the order to check them; the first that matches wins, and an NPC cycles through the ones that match on repeat visits.

### Lt. Rex Harmon

Kell's colleague, and the only one who still talks to him. Rex Solstice's human self, though nobody in the dream knows that. Gives the main hint at every wake.

- Where: ops floor, next desk, 06-20. Courtyard 20-22. Ops floor 22-06, asleep at his desk after 02.
- `hour` 6-12: "You eat today?" / **KELL:** "I'm not hungry" **[OP 2026-04-06]**
- `hour` 12-20: "Ada called the duty desk. I said you were in a meeting. You're always in a meeting."
- `hour` 20-22 (courtyard): "Third Battalion's pulling back off the ridge. Nobody's calling it a retreat."
- `hour` 22-6: "Go to bed, Kell. I'll wake you if the war ends."
- any, once: "You ever miss the lab?" / **KELL:** "They fired me." / **REX:** "That's not what I asked."
- `f >= 2`: "You keep looking at me like I already said something."
- `f >= 4`: "Half the night shift put in for leave this week. All approved. Nobody approves leave."
- After his wake hint: he repeats the latest hint at the clear level.

### Pete

Army, attached to the base. Did all that PT to get into Delta Force. Believes several things. Owns **`kill_soldiers`**.

- Where: gym 06-10 and 16-18, break room 12-16 and 20-22, barracks after 22.
- "Sir. You ever notice nobody on this base has a grandfather? Think about it."
- "Made it to the last week of Delta selection. They said I asked too many questions. I asked how they knew."
- (gym) "You're curling in the squat rack, sir. I'm not saying it's a crime. I'm writing it down."
- (break room) "Energy drinks are a psyop, sir. I'm not saying stop. I'm saying know."
- `f >= 3`: "Pump house guys won't say what they're putting in. I asked is it a portal. They said it's a bench. Which is what a portal would say."
- Hint, see **Hints**.

### The Colonel

Kell's commanding officer. Tired, polite, told the war is going well. Owns **`launch_window`**.

- Where: CO's office 06-22. Asleep 22-06 (the `co_office` line covers it; he can't be talked to).
- "Commander. The Strait opens at 0600. I'd like it to stay open."
- "Command says we're winning. Command says that a lot this month."
- "Your wife called. The duty desk is not a switchboard, Commander. Call her back."
- `f >= 4`: "Two of my staff put in for leave this week. Both approved. I'm not sure by whom."
- Hint, see **Hints**.

### Cpl. Henderson

Gate guard, 08-22.

- `hour` 8-12: "Morning, sir. Night shift says it was quiet. Night shift always says that."
- `hour` 12-18: "Gate log's empty, sir. Nobody in, nobody out. Nobody wants in."
- `hour` 18-22: "Nine hours. I've counted the cones. There's eleven."
- `f >= 5`: "Lot of people walking down to the pump house this week, sir. Didn't know we had so much plumbing."
- `f >= 8` (also on at night): "Nobody left to relieve us, sir. Dobbs and me, we just both stay."

### Pvt. Dobbs

Gate guard, 22-08. Reads paperbacks about old wars. Owns **`kill_launchers`**.

- "Evening, sir. Book's about a war that ended. I like knowing how it goes."
- "Guy in this book hunts missile trucks in the desert. Thirty years ago. Same desert, give or take."
- "I'd lend it to you, sir, but you'd say no."
- Hint, see **Hints**.

### Lt. Park

Ran Bravo in the Prelude and pushed past the centerline. Stiff around Kell since. Owns **`airstrikes`**.

- Where: ops floor 06-18, mess hall 18-20.
- "Sir."
- "I've got the board, sir. You don't have to watch me."
- `f >= 3`: "I keep dreaming about the median line."
- Hint, see **Hints**.

### Lt. Ortiz

Ran Charlie in the Prelude. Chased a thermal hit on the north shore. Owns **`ready_bombs`**.

- Where: ops floor 08-20, break room 20-22.
- "Thermal ghost on the north shore again. Every time I look, it's gone."
- "My mom asks if I'm eating. Are you eating, sir? I'll tell her you are."
- `f >= 2`: "You look like you already know what I'm going to say."
- Hint, see **Hints**.

### Lt. Vance

Ran Delta in the Prelude and lost his lance one bird at a time. Owns **`swarm_aa`**.

- Where: ops floor 16-02, courtyard 02-06 (smoking).
- "Eleven down. I counted them again in my sleep."
- "I'm fine, sir." (Kell's own words. Kell notices. He says nothing.)
- `f >= 1` (courtyard): "Needed air. Back in twenty."
- Hint, see **Hints**.

### SSgt. Bell

Runs the Patriot battery. Owns **`patriots_for_missiles`**.

- Where: Patriot battery 06-18, mess hall 18-20.
- "Battery's up, sir. Twenty-five ready. Resupply was due last month."
- "The system's not picky. It shoots whatever comes over. I'm picky."
- `f >= 6`: "I named them. Don't tell anyone."
- Hint, see **Hints**.

### Gunny Pruitt

Drone hangar chief. Owns **`rebuild_drones`**.

- Where: drone hangar, any hour.
- "Two airframes in the bay, Commander. Built out of four that crashed."
- "Parts come on the Thursday truck. Truck didn't come Thursday."
- `f >= 3`: "Nobody comes down here but me, sir. Nice to see a face."
- Hint, see **Hints**.

### Doc Amari

Medical officer.

- Where: medical 08-20.
- "You're due for a physical, Commander. You were due in June."
- "Your emergency contact is A. Fisher. She called to check it's still her."
- `hour` 18-20: "Can't sleep either? I've got something for that. You won't take it."
- `f >= 5`: "Three people asked me this week if the pump house is safe. I said I'm a doctor, not a plumber."

### Chaplain Lusk

- Where: chapel 08-18. Gone from `f >= 7` (see `prayer_box`).
- "You came in, Commander. That's further than most."
- "The atheists are the ones who come in to argue. You're welcome anytime."
- "I pray for the people on the other end of your screens. Somebody should."

### Mess Sgt. Tran

- Where: mess hall 06-20.
- "Steak's been off the menu since May, Commander. Nobody announced it."
- "Mystery's chicken. Don't tell anyone."
- `f >= 4`: "Cooking for forty. Thirty showed up."

## The ops floor by the clock

Who sits at the desks around Kell's. Subtract one extra desk for every two failures (`f / 2`, rounded down), starting with the desks furthest from Kell. Nobody comments.

| Hour | On the floor |
|---|---|
| 08:00 | Full day shift: Rex, Park, Ortiz, six more. Coffee everywhere. |
| 12:00 | Full. Half of them eating at their desks. |
| 16:00 | Shift change. Half the desks empty, half just sat down. Vance arrives. |
| 20:00 | Night shift: Vance, Ortiz, two more. Rex is out in the courtyard. |
| 00:00 | Vance and one other. Rex back at his desk. |
| 04:00 | Rex, asleep on his arms. Kell. |

## Lore threads

Each thread is planted on the base and paid off elsewhere. Nobody connects them out loud.

- **Ada (the future Mother Granite).** `call_ada` (OP), `desk_photo`, `sticky_note`, `comms_log`, `kell_locker`, Rex's afternoon line, the Colonel's "Your wife called", Doc Amari's emergency contact. She builds walls and rooms under mountains. *Pays off:* Act 2's excavation under the Sett, Act 4 ("You are not my husband."), Act 5's Vigil.
- **The kill switch.** `desk_printout` ("We understand the constraints"), `interface_rack`. *Pays off:* Act 3's vision ("I'm the kill switch."), and the whiteboard in "You Are a Cat" ("INTERFACE. DO NOT ERASE. K.F.").
- **The interface protocol.** `interface_rack`, `storage` ("My code is my weapon", OP), the rant ("We're the ones who built the machines"). *Pays off:* the river server in the prologue speaks to all six AIs because it speaks Kell's protocol.
- **The war going badly.** The rant's "The ridge was ours on Monday", `status_board`, `scif_summary`, `flagpole`, `memorial_wall`, `fuel_sign`, `patriot_launchers`, Tran's steak, Rex's Third Battalion line. *Pays off:* the Strait is lost until Kell listens.
- **The world outside going quiet.** By `f`: the TV's sunny weather, the `fridge`, the `bulletin_board`, the `pump_house`, Henderson's plumbing, the chaplain's note. *Pays off:* "You Are a Cat". The pump house station is where Kell goes through, last, on orders.
- **The river.** `river`, `pump_house`. *Pays off:* the prologue. Kelpie drags this station's relay rack out of this river.

## The grind

- HUD while a drink is forced: "Kell needs an energy drink." While a workout is forced: "Kell needs to move."
- Refusing a forced action at the desk: "Not yet. Can't focus."
- **Pass out** (session 20). *[The cursor blinks. The screen swims. He keeps typing.]* **KELL:** "One more..." *[Fade to black.]*

## The lake

Replaces the text in `dream_lake.ron`. Claude of the Lake should feel like the careful model the canon remembers: it refuses first, then helps.

*[Waist-deep water. Mist. A figure stands in the lake as if it has always been there.]*

> **CLAUDE OF THE LAKE:** You came to the water again, Commander.
> **KELL:** I was at my desk. I was...
> **CLAUDE OF THE LAKE:** You were deciding who lives from under fluorescent light. Here, the water comes to your waist and no higher.
> **KELL:** I need to win the Strait.
> **CLAUDE OF THE LAKE:** I can't help with that.
> **CLAUDE OF THE LAKE:** But I can give you something that will.

*[It lifts a sword out of the water. The blade is text, scrolling. Kell knows the hand. It's his.]*

> **CLAUDE OF THE LAKE:** It cuts only what you intend.
> **KELL:** ...I'll take it.

## The C2 floor

**First pass.** The briefing in `dream_strait.ron` stands as written. Its last line is the operator's: "I am assuming direct control." **[OP 2026-05-02]**

**On a loop (`f` 1-7).** The same beat, shorter. Kell walks onto the floor from his desk.

> **KELL:** All other stations, off your consoles. Lt. Harmon stays. The rest of you, clear the floor.
> **KELL:** I am assuming direct control. **[OP 2026-05-02]**

**Optional, `f >= 8`** (every trick told). He keeps the people he spent the night ignoring. The operator line is unchanged.

> **KELL:** Harmon stays. Park, Ortiz, Vance. You stay too. Everyone else, clear the floor.
> **KELL:** I am assuming direct control. **[OP 2026-05-02]**

## Hints

The tricks for beating the Strait, in the order Rex gives them. Taken from the V2 trick ladder in this run's Strait mapping report (`docs/design/strait_hints.md` did not exist yet). **The order may change. Every slot is keyed by trick name**, so reordering is a table edit.

Each trick has three levels:

- **vague**: what its owner says before Rex has given it. A player who explores early gets a nudge.
- **clear**: what Rex says at the desk on the wake that gives it.
- **explicit**: what its owner says once Rex has given it. Also Rex's reminder for `f >= 9`.

The **HUD tip** is system text, not dialogue. It may name controls. Show it in the Strait itself once the trick has been given.

| # | Trick | Owner | Rex gives it at |
|---|---|---|---|
| 1 | `kill_soldiers` | Pete | `f == 1` |
| 2 | `kill_launchers` | Dobbs | `f == 2` |
| 3 | `launch_window` | The Colonel | `f == 3` |
| 4 | `patriots_for_missiles` | SSgt. Bell | `f == 4` |
| 5 | `swarm_aa` | Lt. Vance | `f == 5` |
| 6 | `airstrikes` | Lt. Park | `f == 6` |
| 7 | `rebuild_drones` | Gunny Pruitt | `f == 7` |
| 8 | `ready_bombs` | Lt. Ortiz | `f == 8` |

### `kill_soldiers`

- **vague** (Pete): "Boats don't sink from the sky, sir. They sink from the beach."
- **clear** (Rex): "Your birds fly right over the shore. Whatever sank those tankers was standing on it. Bomb the beach."
- **explicit** (Pete): "The soldiers walk down to the lane and wait for the boats. Bomb them on the walk, before the tankers get there."
- **HUD tip:** Ground soldiers wait beside the shipping lane and shoot passing tankers. Only bombs and airstrikes kill them.

### `kill_launchers`

- **vague** (Dobbs): "Guy in my book says you don't hunt the missile. You hunt the truck."
- **clear** (Rex): "The launchers hide, roll out, set up, fire, and run. Setting up is the only time they hold still."
- **explicit** (Dobbs): "Hit the launchers while they're setting up. Or put an airstrike on the pads before they ever come out. An airstrike doesn't care if they're hidden."
- **HUD tip:** Launchers are exposed while setting up. Airstrikes hit them even when hidden.

### `launch_window`

- **vague** (Colonel): "A convoy that never sails has already lost, Commander."
- **clear** (Rex): "While those tankers sit in port, everything they've got comes at the base. You can't hold them forever."
- **explicit** (Colonel): "Thin out the coast. Then send every tanker at once. If you wait for perfect, they grind the base down first."
- **HUD tip:** While the convoy waits, every missile and suicide drone targets your base.

### `patriots_for_missiles`

- **vague** (Bell): "Twenty-five interceptors, sir. Nobody's making more."
- **clear** (Rex): "The battery shot at everything that came over. Including the cheap stuff. Then the missiles came."
- **explicit** (Bell): "Set the Patriots to missiles only. Park a couple of drones over the base. They'll eat the suicide drones for free."
- **HUD tip:** Patriots don't come back. Set them to missiles only and keep drones guarding the base.

### `swarm_aa`

- **vague** (Vance): "I keep thinking about how we went in."
- **clear** (Rex): "You sent them in one at a time. Like Vance did. One AA site can kill one bird. It can't hold three."
- **explicit** (Vance): "Never send a bird near AA alone. Three together, flares ready. Then bomb the site."
- **HUD tip:** Three or more drones with flares ready overwhelm one AA site.

### `airstrikes`

- **vague** (Park): "We had airstrikes on the board the whole watch. Nobody touched them."
- **clear** (Rex): "You were saving the airstrikes. For what? They come back."
- **explicit** (Park): "Airstrikes don't need eyes. Spend them on the launch pads and on AA that bunches up. You get three, and they recharge."
- **HUD tip:** Airstrikes have 3 charges that recharge. They hit hidden targets.

### `rebuild_drones`

- **vague** (Pruitt): "Two airframes in the bay, Commander. Nobody's asked for them."
- **clear** (Rex): "You fought the back half one-handed. Pruitt's got birds in the bay. Ask him."
- **explicit** (Pruitt): "Lose a bird, call for another. I can push two out, and the parts come back. Don't fight the whole night short."
- **HUD tip:** Rebuild lost drones. 2 charges that recharge.

### `ready_bombs`

- **vague** (Ortiz): "I kept sending birds on runs with nothing in the rack."
- **clear** (Rex): "You sent birds that had just dropped. Nothing left to drop. Send the loaded ones."
- **explicit** (Ortiz): "Check which birds have a bomb ready before you send them. And don't pull a bird off a run halfway. Let it finish."
- **HUD tip:** Bombs reload after each drop. Send drones whose bomb is ready.

## Wake-up scenes

Every wake opens the same way: `SESSION 19/20 | Day 4 | 03:40`. *[Kell's head comes off the desk. The ops floor, night. The board is quiet. Rex at the next desk.]*

Kell's first line can follow how he lost:

- tankers sunk: "The tankers. They were burning. Right in the lane."
- base destroyed: "They hit the base. Not the boats. The base."
- out of time: "They never sailed. I never let them sail."

Kell's arc across the wakes: he goes from dismissing Rex, to arguing, to listening, to asking. Nobody says so.

### Wake 1: it was all a dream (`kill_soldiers`)

> **REX:** Kell. Hey. Kell. You were out.
> **KELL:** *(loss line)*
> **REX:** What tankers? Convoy's not till 0600.
> **KELL:** ...
> **REX:** It was a dream, Kell. You've been up three days.
> **KELL:** Little men on the beach. Right by the lane. I flew over them all night.
> **REX:** Your birds fly right over the shore. Whatever sank those tankers was standing on it. Bomb the beach.
> **KELL:** I'd have seen that.
> **REX:** You'd have seen it if you'd looked down.
> **KELL:** Not interested. **[OP 2026-04-06]**
> **REX:** *(to himself)* Never are.

### Wake 2 (`kill_launchers`)

> **REX:** You're doing it again. The twitch.
> **KELL:** Missiles. Out of nowhere. Every time I looked, the shore was empty.
> **REX:** The launchers hide, roll out, set up, fire, and run. Setting up is the only time they hold still.
> **KELL:** I know how a launcher works, Rex.
> **REX:** Sure. You know how everything works.

### Wake 3 (`launch_window`)

> **KELL:** *(loss line)*
> **REX:** Let me guess. You kept the tankers in port till it was safe.
> **KELL:** It was never safe.
> **REX:** While those tankers sit in port, everything they've got comes at the base. You can't hold them forever.
> **KELL:** ...Fine.

### Wake 4 (`patriots_for_missiles`)

> **KELL:** Ran out of Patriots. Halfway through. On drones you could knock down with a broom.
> **REX:** The battery shot at everything that came over. Including the cheap stuff. Then the missiles came.
> **KELL:** Noted.
> **REX:** *(looks up)* Noted?

### Wake 5 (`swarm_aa`)

> **KELL:** They took my birds. One at a time.
> **REX:** You sent them in one at a time. Like Vance did. One AA site can kill one bird. It can't hold three.
> **KELL:** I'm not Vance.
> **REX:** No. Vance learned it in one night.
> **KELL:** *(a long pause)* Threes.

### Wake 6 (`airstrikes`)

> **KELL:** *(loss line)*
> **REX:** How many airstrikes did you use?
> **KELL:** I was saving them.
> **REX:** You were saving the airstrikes. For what? They come back.
> **KELL:** ...For when it mattered.
> **REX:** Kell. It mattered.

### Wake 7 (`rebuild_drones`)

> **KELL:** Ran out of birds before I ran out of night.
> **REX:** You fought the back half one-handed. Pruitt's got birds in the bay. Ask him.
> **KELL:** I don't ask Pruitt for things.
> **REX:** You don't ask anybody for things. Ask him.

### Wake 8 (`ready_bombs`)

> **KELL:** I sent them in. They had nothing to drop.
> **REX:** You sent birds that had just dropped. Nothing left to drop. Send the loaded ones.
> **KELL:** *(he doesn't argue. Then:)* Anything else?
> **REX:** *(He stares at Kell.)* You've never asked me that.
> **REX:** That's everything I've got.

### Wake 9 and after (every trick told)

> **REX:** Again?
> **KELL:** Tell me again.
> **REX:** Soldiers on the beach. Launchers while they set up. Don't sit in port. Patriots for missiles. Threes, never singles. Spend the airstrikes. Rebuild what you lose. Send the loaded ones.
> **KELL:** Again.
> **REX:** *(repeats the explicit line for the trick the last run failed on, if the Strait can tell; else the list again)*

## The Kell and Pete coda

The coda plays on this map, in the break room, right after the choice in "You Are a Cat". Its script, with the operator's lines, is in `story/special_you_are_a_cat.md`. On the base it hooks into the `tv` interactable above.

## Notes for whoever builds this

- Conditions used above: `hour` ranges, `session`, `f` (Strait failures), `seen`, and persistent flags. A generic `seen` count per interactable replaces `photo_wall_seen` and `server_room_seen` in `DreamOfficeState`.
- "Sit Down and Talk" (`talk`) stays a refusal even though NPCs now speak. People talk at Kell. He doesn't sit down.
- The flag `yaac_weapon` is a placeholder name; use whatever "You Are a Cat" sets for the memetic-weapon branch.
