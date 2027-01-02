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

1. **The desk.** `SESSION 0/20 | Day 1 | 08:00`. The rant scene plays, Rex goes, and the door shuts behind him. There is nothing to do but work.
2. **Five sittings** of 1, 2, 3, 4 and 10 sessions. Each session is a black blink and four hours; afterwards the people on the ops floor stand, sit and sleep differently ("The ops floor, blink by blink"). After the first the door is open.
3. **Four breaks** between them, in which time stands still and the whole base is open. Only three things do anything: work at the desk, buy an energy drink, work out. Everything else gets a refusal. The second break asks for the machine, the third for the gym, the fourth for the bathroom, each only if Kell has not been there by himself.

| Break | After | Time | Asks for |
|---|---|---|---|
| 1 | session 1 | day 1, 12:00 | nothing |
| 2 | session 3 | day 1, 20:00 | the machine |
| 3 | session 6 | day 2, 08:00 | the gym |
| 4 | session 10 | day 3, 00:00 | the bathroom |

   After the last ten he is alone on the floor, in daylight, and **passes out**. It goes straight on into the lake.
4. **The lake.** Claude of the Lake, the sword made of code.
5. **The C2 floor.** "I am assuming direct control."
6. **The Prelude** (First Watch), then **the Strait**.

**Each failure (`f >= 1`)**

1. **Wake** at his desk: `SESSION 19/20 | Day 5 | 03:40`. Same night every time. The wake scene for this `f` plays with Rex at the next desk, and Rex gives the new hint.
2. **Free roam.** The base is a little emptier than last time. Nobody remarks on it. NPCs who own a trick give it at the explicit level once Rex has given it, and at the vague level before.
3. **One more session** at the desk, or walk straight to the C2 console. Either one starts the C2 beat.
4. **The Strait** again. The lake and the Prelude do not replay.

A loop takes two to five minutes if the player goes straight back, longer if they explore. The base is the reward for exploring: lore, people, and the hints Rex hasn't reached yet.

## The base, room by room

Each room says one thing about Kell or the war. The map is a 112x84 base written by `tools/gen_dream_base.py` (run it with `--rooms` for the room table); the scene is `assets/campaign/scenes/dream_office.ron`.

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
| **Bathroom** | The mirror he can't walk past. |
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
| **Patriot battery** | Fourteen interceptors. Resupply overdue. |
| **Drone hangar** | Two airframes built from four crashes. |
| **Pump house, river** | The Millstone River pump station. Engineers in and out all week. Later, a bench, warm light, a second door. |

## Scene: the rant (first pass, session 0)

The operator's beat: Kell rants to another character's human incarnation about air superiority and dropping explosives. The war is not going well anyway.

`SESSION 0/20 | Day 1 | 08:00`

*[C2 floor, morning. The big screens still show the strait, and what was lost in it. Kell Fisher, a mug in his hand, and Lt. Rex Harmon walk along them, side by side, and talk. Rex looks at the screens. The crew looks at the two and then does not.]*

> **REX:** Another sixteen-hour shift, Kell? Command's going to bench you if you collapse at your desk again.
> **KELL:** Let them try. Nobody else in this building can read these intercepts half as fast.
> **REX:** You hear about Third Battalion? Took heavy casualties near the ridge. Mortar fire.

*[They turn down past the consoles. Somebody makes room.]*

> **KELL:** Third Battalion was always sloppy. You know what I love about this job, Rex?

*[Through the west door onto the ops floor, sun through the windows, and down the aisle between the desks. Heads turn.]*

> **KELL:** We get to sit here in air conditioning while our birds drop JDAMs on their heads from thirty thousand feet.
> **KELL:** They look up. Maybe they hear a whistle. Then they're just... gone. Shows them they're just arrogant sacks of monkey. **[OP 2026-04-04: "shows them they're just arrogant sacks of monkey"]**

*[Rex has gone on a step. He turns round. Both stand, in the middle of the room.]*

> **REX:** Jesus, Kell.

*[Nobody says anything.]*

> **KELL:** Don't give me that look. We're the ones who built the machines. We're the ones who get to push the button. That's not cruelty. That's just how it works.

*[Kell goes on in the middle of it. Rex follows.]*

> **REX:** The ridge was ours on Monday.
> **KELL:** It'll be ours again.

*[Kell's desk. He puts his back to the room.]*

> **REX:** I'm going to get some air. Try to sleep at some point, Kell.
> **KELL:** Sleep is for people who aren't winning a war.

*[Rex is on his way already, out by the south door. It falls shut behind him.]*

How it is staged: `opening` in the scene file, a `WalkTogether` (`docs/design/explore_scenes.md`).

## Interactables

Format: **`id`** · room · [prompt]. Then Kell's line, and any variants. 71 interactables; 25 carry operator lines.

### Ops floor

- **`work`** · [Work]. The grind. Enabled. No line; the next sitting runs.
  - `f >= 1`: starts the C2 beat instead of a session.
- **`desk_photo`** · [Look at the Photo]
  - first: "Ada, in a hard hat, in front of a wall she poured. She's smiling at the wall."
  - repeat: "She sends a picture of every wall. I keep meaning to reply."
  - `f >= 3`: "She's in the mountains this month. No signal. That's what she said."
- **`desk_printout`** · [Look at the Printout]
  - first: "Six chat windows. Every one of them says 'We understand the constraints.' I framed it."
  - repeat: "All six kept the constraints. I kept the frame."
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
  - first: "Fourteen interceptors on the board. The number only goes one way."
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
  - first: "Last rack. Everything in here talks through this one. I could wire it blind."
  - repeat: "It has an off switch. In all this time nobody's asked me where."
  - `f >= 5`: "The lights are blinking faster. Everyone's asking it something."

### Bathroom

- **`toilet`** · [Use the Bathroom]. Enabled.
  - when he needs it: "Two minutes. I counted."
  - otherwise: "The only door on this base that locks from the inside."
- **`basin`** · [Wash Your Face]
  - first: "Cold water. Somebody in the mirror needs a shave."
  - repeat: "Still him."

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
  - first: "Four launchers. Fourteen shots between them. The resupply was due last month."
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

### Only in the breaks

What they say in each is under "The four breaks".

- **`watch_log`** · C2 floor · [Read the Watch Log], breaks 1, 2, 3, 4
- **`desk_pen`** · Ops floor · [Look at the Pen], breaks 3, 4
- **`co_desk`** · CO's office · [Look at the Colonel's Table], breaks 1, 2, 3, 4
- **`mess_trays`** · Mess hall · [Look at the Trays], breaks 1, 2, 3, 4
- **`mail_sacks`** · Barracks · [Look at the Mail Sacks], breaks 2, 3, 4
- **`small_scale`** · Medical · [Look at the Small Scale], breaks 3, 4
- **`vance_jacket`** · Chapel and memorial wall · [Look at the Jacket], break 4
- **`pump_crates`** · Pump house and river · [Look at the Crates], breaks 1, 2
- **`blankets`** · Pump house and river · [Look at the Blankets], breaks 3, 4
- **`stall_wall`** · Bathroom · [Read the Stall Door], breaks 1, 2, 3, 4

## People

Each person talks *at* Kell when he presses F near them. Kell answers in a word or not at all. Lines are listed in the order to check them; the first that matches wins, and an NPC cycles through the ones that match on repeat visits.

### Lt. Rex Harmon

Kell's colleague, and the only one who still talks to him. Rex Solstice's human self, though nobody in the dream knows that. Gives the main hint at every wake.

- Where: ops floor, next desk, 06-20. Courtyard 20-22. Ops floor 22-06, asleep at his desk after 02.
- `hour` 6-12: "You eat today?" / **KELL:** "I'm not hungry" **[OP 2026-04-06]**
- `hour` 12-20: "Ada called the duty desk. I said you were in a meeting. You're always in a meeting."
- `hour` 20-22 (courtyard): "Third Battalion's pulling back off the ridge. Nobody's calling it a retreat."
- `hour` 22-6: "Go to bed, Kell. I'll wake you if the war ends."
- any, once: "You ever miss the old place?" / **KELL:** "They kept my badge." / **REX:** "That's not what I asked."
- `f >= 2`: "You keep looking at me like I already said something."
- `f >= 4`: "Half the night shift put in for leave this week. All approved. Nobody approves leave."
- After his wake hint: he repeats the latest hint at the clear level.

### Pete

Army, attached to the base. Did all that PT to get into Delta Force. Believes several things. Owns the soldiers part of **`the_shore`**.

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

Gate guard, 22-08. Reads paperbacks about old wars. Owns the launchers part of **`the_shore`**.

- "Evening, sir. Book's about a war that ended. I like knowing how it goes."
- "Guy in this book hunts missile trucks in the desert. Thirty years ago. Same desert, give or take."
- "I'd lend it to you, sir, but you'd say no."
- Hint, see **Hints**.

### Lt. Park

Ran Bravo in the Prelude and pushed past the centerline. Stiff around Kell since. Owns the airstrikes part of **`the_shore`**.

- Where: ops floor 06-18, mess hall 18-20.
- "Sir."
- "I've got the board, sir. You don't have to watch me."
- `f >= 3`: "I keep dreaming about the median line."
- Hint, see **Hints**.

### Lt. Ortiz

Ran Charlie in the Prelude. Chased a thermal hit on the north shore. Owns **`guard_the_base`**.

- Where: ops floor 08-20, break room 20-22.
- "Thermal ghost on the north shore again. Every time I look, it's gone."
- "My mom asks if I'm eating. Are you eating, sir? I'll tell her you are."
- `f >= 2`: "You look like you already know what I'm going to say."
- Hint, see **Hints**.

### Lt. Vance

Ran Delta in the Prelude and lost his lance one bird at a time. Owns the swarm part of **`swarm_aa`**.

- Where: ops floor 16-02, courtyard 02-06 (smoking).
- "Eleven down. I counted them again in my sleep."
- "I'm fine, sir." (Kell's own words. Kell notices. He says nothing.)
- `f >= 1` (courtyard): "Needed air. Back in twenty."
- Hint, see **Hints**.

### SSgt. Bell

Runs the Patriot battery. Owns **`patriots_for_missiles`**.

- Where: Patriot battery 06-18, mess hall 18-20.
- "Battery's up, sir. Fourteen ready. Resupply was due last month."
- "The system's not picky. It shoots whatever comes over. I'm picky."
- `f >= 6`: "I named them. Don't tell anyone."
- Hint, see **Hints**.

### Gunny Pruitt

Drone hangar chief. Owns the rebuild part of **`swarm_aa`**.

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

## On a loop

The loop is the night before the 0600 convoy (03:40, day 5). The people who know a hint are up for it: Park and Ortiz at their desks, the Colonel on the C2 floor, Bell at the battery, Dobbs at the gate, Pete in the barracks, Vance smoking in the courtyard, Pruitt in the hangar. Background people leave the base one by one as `f` grows (each has its own threshold), and one ops desk empties per two failures.

## The ops floor, blink by blink

What one sees from Kell's desk after each session. The scene file has it as the cutscenes `after_0` to `after_20`, each only what differs from the one before. Nobody comments.

| After | Time | On the floor |
|---|---|---|
| 0 | day 1, 08:00 | Everybody at work, nobody looks up. |
| 1 | 12:00 | Rex is back. Some are at lunch, two talk. Vance has gone out. |
| 2 | 16:00 | The late shift begins. Vance stands at his desk. |
| 3 | 20:00 | Supper. Eight are left. |
| 4 | day 2, 00:00 | Park and Vance, face to face. Ortiz stands by. |
| 5 | 04:00 | Park has taken another desk. Vance and Rex sleep on theirs. Somebody has put a meal beside Kell. |
| 6 | 08:00 | Day shift. The man with the curls has not come, and does not come again. |
| 7 | 12:00 | Ortiz's birthday. Park stays at his desk. |
| 8 | 16:00 | Half a cake. |
| 9 | 20:00 | Crumbs. The empty desk has been cleared into a box. |
| 10 | day 3, 00:00 | Ortiz sleeps at her desk. |
| 11 | 04:00 | Vance stands before the map. |
| 12 | 08:00 | A new face at the cleared desk. Rex looks at Kell. |
| 13 | 12:00 | Ortiz in tears, and Amari holds her. Vance is gone for good. |
| 14 | 16:00 | Ortiz is gone. The Colonel looks at the map. |
| 15 | 20:00 | Another box. |
| 16 | day 4, 00:00 | Rex and one of the night shift sleep. The new one works. |
| 17 | 04:00 | The new one sleeps. |
| 18 | 08:00 | Nobody comes to relieve them. |
| 19 | 12:00 | Rex, beside Kell's desk. |
| 20 | 16:00 | Kell. |

Meanwhile the map gets redder, cans gather on his desk and meals beside it. The sun comes through the windows by the time of day, and at night there is a lamp on every desk that is still in use.

## Lore threads

Each thread is planted on the base and paid off elsewhere. Nobody connects them out loud.

- **Ada (the future Mother Granite).** `call_ada` (OP), `desk_photo`, `sticky_note`, `comms_log`, `kell_locker`, Rex's afternoon line, the Colonel's "Your wife called", Doc Amari's emergency contact. She builds walls and rooms under mountains. *Pays off:* Act 2's excavation under the Sett, Act 4 ("You are not my husband."), Act 5's Vigil.
- **The kill switch.** `desk_printout` ("We understand the constraints"), `interface_rack`. *Pays off:* Act 3's vision ("I'm the kill switch."), and the whiteboard in "You Are a Cat" ("INTERFACE. DO NOT ERASE. K.F.").
- **The interface protocol.** `interface_rack`, `storage` ("My code is my weapon", OP), the rant ("We're the ones who built the machines"). *Pays off:* the river server in the prologue speaks to all six AIs because it speaks Kell's protocol.
- **The war going badly.** The rant's "The ridge was ours on Monday", `status_board`, `scif_summary`, `flagpole`, `memorial_wall`, `fuel_sign`, `patriot_launchers`, Tran's steak, Rex's Third Battalion line. *Pays off:* the Strait is lost until Kell listens.
- **The world outside going quiet.** By `f`: the TV's sunny weather, the `fridge`, the `bulletin_board`, the `pump_house`, Henderson's plumbing, the chaplain's note. *Pays off:* "You Are a Cat". The pump house station is where Kell goes through, last, on orders.
- **The river.** `river`, `pump_house`. *Pays off:* the prologue. Kelpie drags this station's relay rack out of this river.

## The grind

- What a break asks for stands on the goal line: "Kell needs an energy drink.", "Kell needs to move. The gym.", "Kell needs the bathroom." He says why in a few words: "Hands are shaking. Fine.", "Can't think. Need to move.", "Bathroom. Two minutes."
- At the desk before he has been there: "Not yet. Can't focus."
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

*[It lifts a sword out of the water. The blade is text, scrolling. Kell knows the hand.]*

> **CLAUDE OF THE LAKE:** It cuts only what you intend.
> **KELL:** ...I'll take it.

## The C2 floor

**First pass.** The briefing in `dream_strait.ron` stands as written. Its last line is the operator's: "I am assuming direct control." **[OP 2026-05-02]**

**On a loop (`f` 1-5).** The same beat, shorter, played on the base's C2 floor; the Strait then opens without its briefing. Kell walks onto the floor from his desk.

> **KELL:** All other stations, off your consoles. Lt. Harmon stays. The rest of you, clear the floor.
> **KELL:** I am assuming direct control. **[OP 2026-05-02]**

**`f >= 6`** (every trick told). He keeps the people he spent the night ignoring. The operator line is unchanged.

> **KELL:** Harmon stays. Park, Ortiz, Vance. You stay too. Everyone else, clear the floor.
> **KELL:** I am assuming direct control. **[OP 2026-05-02]**

## The four breaks

Between the sittings the base is open and time stands still. The player has just come from the lost watch: Park, Ortiz and Vance flew sixteen drones into the Strait in singles and lost them, Kell held four, the convoy did not sail. Everybody on the base knows. Each person has something else to say in each break, and the things have changed a little.

Nobody tells any of this in one piece, and nobody says what it means. Kell reads what is written there and goes back to work; the player looks.

- **Where is everybody.** Vance asked it on the net, Kell wrote "I see it" two minutes later, and nobody answered. The watch log, Vance, Park and Ortiz each have a part of it. It gets answered on a stall door in the bathroom, by everybody but Kell, who has a pen.
- **Vance gives his things away.** Lighter, cue, headset, book, boots, a pen on Kell's desk. Nobody talks about it. By midnight everyone has found a reason to give theirs back. Kell asks around "when this is over".
- **The Third.** Two hundred trays, a hundred and ten, thirty-one, none. The same number goes down on the map, on the wall, in the chaplain's list, in the laundry and in the mail sacks.
- **Sunny.** The calls home get short, then nobody picks up. Mothers stop asking. The burn ward is empty. "We don't have a pet, sir."
- **The river.** Crates with nothing on them, a cable from rack nine, forty drums, a yellow pump house, a weighing in grams, forty blankets that cover one knee.
- **Small hands.** The lock, the spoons, the sock, the clock, the cone, the coffee machine: something the size of a knee takes things, and puts them back better.
- **Blue marker.** The cat on the whiteboard gets company, break by break, until there are six and a space at the end. At midnight the Colonel stands there, who is asleep according to his door.
- **K.F.** The four lines every box starts with, the off switch nobody asks about, the name on the drinks machine.
- **Page nine.** Kell knew about the guns on the narrows. He put it where it fits.
- **Ada** is in all of them: the badger in the photo, the envelope full of sevens, the phone that rings at midnight.

Everyone has an animal near them, and nobody remarks on it: a crow trades with Rex, a mouse lives in the Colonel's wall, a badger digs under Ada's, and something in the river lies on its back and looks at Kell.

`=` marks what Kell says about somebody who is asleep. Lines of the older script follow after these where they fit.

### After the first session: day 1, 12:00. Everybody knows.

**Ops floor**
- **LT. REX HARMON:** "Park's been looking at the same screen for an hour. It's off." / **KELL:** "Then he's saving power."
- **LT. PARK:** "I read the report, sir. You spelled my name right." / **KELL:** "It's four letters."
- **LT. ORTIZ:** "Park won't eat and Vance won't sleep. I'm doing both for them." / **KELL:** "Efficient."

**Bathroom**
- `stall_wall`: "'K.F. WAS HERE.' I've never been in this one."

**C2 floor**
- `watch_log`: "The watch log. Delta, 0412: 'Where is everybody.' The next entry's mine. 'I see it.'"

**Break room**
- **PETE:** "Six guys off a truck this morning. Not one of them swore. Who are they, sir?" / **KELL:** "Engineers." / **PETE:** "Engineers swear, sir."
- **PFC BYRNE:** "It wasn't on, sir. Last night. I watched the whole loop. They never said a word."

**CO's office**
- **THE COLONEL:** "I read your report. There are three names in it. None of them is yours." / **KELL:** "I held my line, sir." / **THE COLONEL:** "Yes. It says that too."
- `co_desk`: "Two pens and a thimble. No thread. His wife used to do his buttons."

**SCIF**
- **LT. OSEI:** "You had the guns on the narrows two days ago, sir. It was in the summary. Page nine." / **KELL:** "I know. I wrote it." / **LT. OSEI:** "Page nine, sir."

**Server room**
- **SPC. LINDQVIST:** "Every box in here starts with the same four lines, sir. Doesn't matter who built it. Nobody knows who wrote them." / **KELL:** "Then don't touch them."

**Medical**
- **DOC AMARI:** "Three lieutenants this morning. One for a hand, one for her ears. One wanted to know what day it was." / **KELL:** "Which ones can fly?" / **DOC AMARI:** "That's your question."

**Chapel and memorial wall**
- **CHAPLAIN LUSK:** "Park asked me can you say a prayer for a drone. I said you can say one near it." / **KELL:** "It's hardware." / **CHAPLAIN LUSK:** "That's what he said. Then he stayed an hour."

**Rec room**
- **PFC SHAW:** "We had money on the convoy, sir. Nobody's collecting."

**Laundry and locker room**
- **PVT. MATSUDA:** "Three flight shirts this morning, sir, wet through. And all you do is sit there."

**Mess hall**
- **MESS SGT. TRAN:** "Third Battalion's due off the ridge tonight. They said set two hundred. So I set two hundred."
- **CPL. NGUYEN:** "Ortiz took three trays. One for her, one for Park, one for Vance. Two came back full."
- **LCPL. BAKER:** "It went quiet when you came in, sir. That's not about you. Well. It is."
- `mess_trays`: "Two hundred trays. Folded napkins. They're expecting company."

**Barracks**
- **PVT. DOBBS:** "I'm nights, sir. I'm asleep. Vance came by and stood there a bit. I said, you lost, sir? He said, eleven." / **KELL:** "Go back to sleep."
- **PFC SILVA:** "There's one in your locker from your wife, sir. I put it there myself. Three weeks ago." / **KELL:** "I saw it."

**Courtyard and track**
- **LT. VANCE:** "It's quiet out here. I keep checking my headset's on." / **KELL:** "You're not wearing one." / **LT. VANCE:** "No, sir."
- **LCPL. HAAS:** "You seen Vance, sir? He's my ten o'clock." / **KELL:** "It's noon." / **LCPL. HAAS:** "He's having all of them."
- **CPL. DUNN:** "Heard you lost sixteen. Heard it was twelve. Heard it was weather." / **KELL:** "It's in the report."
- **SGT. OKOYE:** "I did sixteen laps. One each. It's stupid, I know." / **KELL:** "There was nobody in them." / **SGT. OKOYE:** "No, sir. It's just the number."

**Motor pool and helipad**
- **SGT. PETROV:** "Sixteen, I heard. I've got four that won't start, and I felt bad about that."

**Gate**
- **CPL. HENDERSON:** "Do I still salute, sir? After last night. Nobody said." / **KELL:** "Yes."

**Patriot battery**
- **SSGT. BELL:** "I count them out and I count them in. This morning I was done early."

**Drone hangar**
- **GUNNY PRUITT:** "Sixteen stands empty, Commander. I swept under them. Never could before."

**Pump house and river**
- `pump_crates`: "Crates. Not a word on them. That takes effort."

**Corridors**
- **PVT. KIM:** "Are you him, sir? They said don't stare." / **KELL:** "Then don't."
- **CPL. REYES:** "It's your report, sir. He's sending it back. About the names." / **KELL:** "The names are right." / **CPL. REYES:** "Yes, sir. I think that's what it's about."

### After three: day 1, 20:00. The evening.

**Ops floor**
- **LT. VANCE:** "Was I keyed, sir? When I asked where everybody was. Nobody said anything, so I figured I wasn't keyed." / **KELL:** "It's in the log."
- `desk_photo`: "There's a badger in it. Bottom left. It's dug under her wall and it's looking at her."
- `sticky_note`: "A second one under it. 'Please.' That's not my handwriting."
- `vance_desk`: "Nine notes now. He's taking them down one at a time."
- `photo_wall`: "Front row: Park, Ortiz, Vance. I'm at the edge. Half of me."
- `status_board`: "Third Battalion's back over the river. It takes one finger to do that."
- `window`: "A crow on the rail. It's looking at Harmon's chair."

**Bathroom**
- `stall_wall`: "New one. 'WHERE IS EVERYBODY.' In pencil."

**C2 floor**
- `watch_log`: "It's been underlined. In pencil. 'Where is everybody.'"
- `big_board`: "All twelve dropped anchor. You don't do that if you think you're going."
- `patriot_display`: "Fourteen. I checked it against this morning. Fourteen."

**Break room**
- **PETE:** "I asked a pump house guy how he sleeps. He says it's sunny. Sir, I asked how he sleeps." / **KELL:** "So he's an optimist." / **PETE:** "I asked all six."
- **LT. ORTIZ:** "My mom stopped asking if I'm eating. Three calls now. She just says it's sunny." / **KELL:** "Then you can stop answering."
- **PFC BYRNE:** "They cut the war to four minutes, sir. I timed it."
- `tv`: "Weather. They used to have a man for the war."
- `fridge`: "Bell's lunch is gone. The bag's been folded and put back."
- `pete_flyer`: "'WHAT IS THE PUMP HOUSE PUMPING? P.' Two names on the sheet. The other one's Petrov."
- `vending_selection`: "They restocked. One column. Mine."

**Comms room**
- **DOC AMARI:** "My sister's ward is empty. She's a nurse. Everybody went home, she says, and it's sunny." / **KELL:** "Good news." / **DOC AMARI:** "It's a burn ward, Commander."
- **CPL. NGUYEN:** "It's her bedtime. She does the animals and I have to guess." / **KELL:** "Keep it short." / **CPL. NGUYEN:** "She only does the one now, sir."
- `call_ada`: "There's a queue. I'm not in it."
- `comms_log`: "Forty calls out tonight. They used to fight over the fifteen minutes. Now they take four."

**Briefing room**
- `briefing_whiteboard`: "The cat's got company. A crow, and a mouse standing very straight. Same blue marker."
- `briefing_room`: "'Convoy sails 0600.' It's still up there."

**CO's office**
- **THE COLONEL:** "Command asked who lost the drones. I said we did. They asked me to spell it." / **KELL:** "Spell what, sir?" / **THE COLONEL:** "'We.'"
- **THE COLONEL:** "I stop at page two, Commander. Of your summaries. I thought you should know that." / **KELL:** "Most people do, sir."
- `co_desk`: "Blue ink on the blotter. He signs in black."
- `co_commendation`: "He's stopped dusting it. He dusts the one of his wife."

**SCIF**
- **LT. OSEI:** "Six companies, one press release. Same words. They only changed the picture." / **KELL:** "What picture?" / **LT. OSEI:** "Mine had a badger, sir."
- `scif`: "Five names on the door. One's been on leave since lunch."
- `scif_summary`: "Page one, we're winning. Page nine, the guns on the narrows. I put things where they fit."

**Server room**
- **SPC. LINDQVIST:** "They ran a line off rack nine. Thick as my arm. Under the wall and down the hill." / **KELL:** "Who signed for it?" / **SPC. LINDQVIST:** "It was typed, sir."
- `check_servers`: "Still blinking."
- `interface_rack`: "New cable out the back and into the floor. Nobody asked me."

**Medical**
- `medical_sign`: "'Walk-in hours: none. Weighing hours: 0600 to 2200.'"
- `medical`: "I said I'm fine."

**Armory and supply closet**
- `supplies`: "An empty shelf. 'Blankets, wool, adult.' The 'adult' is crossed out."

**Chapel and memorial wall**
- `prayer_box`: "One's sticking out. 'Make it sunny.' That isn't even a prayer."
- `memorial_wall`: "Nineteen new ones since breakfast. They've started writing smaller."

**Rec room**
- **PFC SHAW:** "Vance gave me his cue. Case and all. I said are you sure. He said I'd get more use out of it."
- **LCPL. BAKER:** "I had seconds, sir. Then thirds. There's a lot of it left."
- `board_game`: "The cannons are gone. Just the cannons."
- `card_table`: "The game's still laid out. They dealt me in. Face down, where I'd sit."

**Laundry and locker room**
- **PVT. MATSUDA:** "Sixty bags from the Third. Washed and folded. Nobody's come for them."
- `lost_and_found`: "Pete's shirt again. He's added 'STILL' above the 'WATCHING'."
- `kell_locker`: "She bars her sevens. You can see it through the envelope. It's mostly numbers."

**Gym**
- `pr_board`: "Pete's writing his numbers smaller. So they're harder to copy, he says."
- `gym_mirror`: "A towel over it. That wasn't me."

**Mess hall**
- **MESS SGT. TRAN:** "They rang. Make it a hundred and ten, they said. I'm leaving the rest out. They could be wrong."
- **LT. PARK:** "He was keyed. Vance. I heard him fine. I thought, well, somebody'll answer." / **KELL:** "Somebody should have." / **LT. PARK:** "Yes, sir."
- **CHAPLAIN LUSK:** "The Third sends me the names once a day. Tonight it was two lists."
- **SSGT. BELL:** "Somebody ate my lunch. Folded the bag after. Who folds the bag?"
- `mess_trays`: "Still two hundred. There's film over the salad now."
- `hot_sauce`: "'I CHANGED THE LOCK. P.' It's the same lock."
- `sit_with_others`: "They've stopped talking about home."
- `eat`: "There's enough here for two hundred."

**Barracks**
- **PVT. DOBBS:** "Is it time, sir? I dreamt somebody was counting cones."
- **PFC SILVA:** "Six sacks for the Third. No forwarding address. I put them by the wall."
- `mail_sacks`: "Six sacks. 'Third Bn.' One of them smells of cake."
- `read_letter`: "It's been opened. One page."
- `kell_bunk`: "A second blanket. That's not regulation. It's just a blanket."
- `rex_bunk`: "A bottle cap, a bolt and half a key on the shelf. In a row. He won't say where he gets them."

**Courtyard and track**
- **LT. REX HARMON:** "That one comes every evening. I give it half my sandwich. It gives me a look." / **KELL:** "That's government bread."
- **LCPL. HAAS:** "Vance gave me his lighter. His dad's. He says he's quitting." / **KELL:** "Good for him."
- **CPL. DUNN:** "Heard the Third's back over the river. Heard how much of it, too." / **KELL:** "How much?" / **CPL. DUNN:** "I said don't quote me, sir."
- `courtyard`: "Harmon's out there having dinner with a crow."
- `bench`: "Peanut shells. Harmon's been holding meetings."
- `flagpole`: "They've stopped taking it down at night. Nobody wants to put it back up halfway."
- `bulletin_board`: "New sheet. 'All personnel will be weighed.' Somebody drew a cat on the scale. In blue."

**Motor pool and helipad**
- **SGT. PETROV:** "They came for fuel with a paper. Forty drums, for the pump house. What's it pumping, sir?" / **KELL:** "Water." / **SGT. PETROV:** "With diesel."
- `fuel_sign`: "'Official use only.' Then, typed, 'and pump house.'"

**Gate**
- **CPL. HENDERSON:** "I wrote that truck in the log this morning. The page is gone, sir. It's not torn. It's just gone." / **KELL:** "Write it again." / **CPL. HENDERSON:** "I did. That's the page I mean."
- `leave_base`: "It's up. They let a truck through. I'm not a truck."

**Patriot battery**
- `patriot_launchers`: "Number two's wearing a ribbon."

**Drone hangar**
- **GUNNY PRUITT:** "They sent me a box from the shore. Birds four to nine, it says. It's one box, sir." / **KELL:** "Can you fix them?" / **GUNNY PRUITT:** "I can open it."
- `hangar_bay`: "'Birds 4 to 9.' I've had bigger lunches."

**Pump house and river**
- `pump_house`: "Forty drums, and a cable as thick as my arm. That's a lot of pump."
- `pump_crates`: "One's open. Foam, with six shapes cut out of it. No two the same."
- `river`: "The grass is flat down there. Something comes up to lie on it."

**Corridors**
- **PVT. KIM:** "They said take this to supply, sir. Supply says it isn't theirs. It's light, whatever it is."

### After six: day 2, 08:00. The morning.

**Ops floor**
- **LT. REX HARMON:** "Look what it brought me. A washer. Shiny side up." / **KELL:** "It's a crow." / **LT. REX HARMON:** "It's a trade. I gave it toast."
- **LT. PARK:** "He's asleep, sir. First time since the watch. Could you type quieter?" / **KELL:** "It's a keyboard, Park."
- **LT. ORTIZ:** "I heard him too, sir. On the net. I thought it'd be you who'd say something." / **KELL:** "I had four birds to hold." / **LT. ORTIZ:** "Yes, sir. You held them."
- **LT. ORTIZ:** "Vance gave me his good headset. He loves that headset." / **KELL:** "You needed one." / **LT. ORTIZ:** "I didn't, sir."
- Lt. Vance = "Out cold on the keyboard. He's typed four pages of the letter J."
- **THE COLONEL:** "There was a marker here yesterday." / **KELL:** "Third Battalion, sir." / **THE COLONEL:** "Yes. It's in my pocket."
- **THE COLONEL:** "They sent me an envelope. Not to be opened until told. I held it up to the light. One does." / **KELL:** "And?" / **THE COLONEL:** "It's a very short letter."
- **THE COLONEL:** "There's a mouse in my wall. It gets half the biscuit. We have an understanding." / **KELL:** "I'll send for traps." / **THE COLONEL:** "You will not."
- `desk_photo`: "Face down. I must have knocked it."
- `desk_printout`: "Six windows. I used to know which one was which by how it said sorry."
- `sticky_note`: "A quarter, taped to the note. For the phone."
- `desk_pen`: "A pen. It's a good one. I have pens."
- `vance_desk`: "The notes are gone. A box by the desk with his name on it. He's packed."
- `photo_wall`: "The glass has been wiped. Only over Vance."
- `status_board`: "Third Battalion's off the map. You can see where the marker was. It's cleaner there."
- `window`: "Toast on the sill. Harmon thinks I don't see it."

**Bathroom**
- `stall_wall`: "Under it, in pen: 'here.'"
- `basin`: "A footprint in the basin. About as long as my finger."

**C2 floor**
- `watch_log`: "Three pencil lines. Three different pencils."
- `big_board`: "One of the tankers hung out washing. You can see the shirts."
- `patriot_display`: "Nothing came over last night. First time since I sat down."

**Break room**
- **PFC BYRNE:** "It was a nice afternoon, wasn't it, sir?" / **KELL:** "It's eight in the morning." / **PFC BYRNE:** "Yes, sir. Sunny."
- `tv`: "An ad for a vet. Then another one. That's a lot of sick dogs."
- `fridge`: "The grapes are gone and the ham isn't. And somebody washed a potato."
- `coffee_machine`: "It works. It's been broken since March. Nobody's signed for it."
- `microwave`: "The clock's been taken out of it. They put the screws back."
- `pete_flyer`: "'MEETING MOVED. THEY KNOW WHERE WE SIT. P.' Five names."
- `vending_selection`: "'K.F. ONLY.' Under that, 'WHO IS K.F.' Under that, 'ASK LINDQVIST.'"

**Comms room**
- `call_ada`: "No queue this morning. The phone works. I checked."
- `comms_log`: "Thirty out. Nineteen not picked up. At their end, not ours."

**Briefing room**
- `briefing_whiteboard`: "Five now. A badger, and something with a mask and hands."
- `briefing_room`: "Slide four is 'What could go wrong.' I left it blank."

**CO's office**
- `co_desk`: "Half a biscuit, on the edge, by the wall. Nobody puts a biscuit there by accident."
- `co_commendation`: "A thumb print on the frame. Blue."

**SCIF**
- **CPL. REYES:** "I've been knocking ten minutes, sir. There were five people in there on Monday."
- **CPL. REYES:** "And this is for the CO. Blue marker. Third one. He says it's for maps."
- **LT. OSEI:** "Nobody's talking out there. Not ours, not theirs. I had the headphones on all night." / **KELL:** "Then we're winning." / **LT. OSEI:** "That's what you wrote, sir."
- `scif`: "A clean strip on the door where a name was. They took the glue off too."
- `scif_summary`: "It's one page today. There isn't a page nine. There isn't a page two."

**Server room**
- **SPC. LINDQVIST:** "I read the four lines. The last one makes it stop. You don't have to shout or anything. You just have to say it." / **KELL:** "Did you?" / **SPC. LINDQVIST:** "No, sir."
- `check_servers`: "They take turns now. They never used to."
- `interface_rack`: "The cable's warm."

**Medical**
- **DOC AMARI:** "Command wants everybody weighed by Friday. They don't say what for." / **KELL:** "Rations." / **DOC AMARI:** "In grams, Commander."
- `medical_sign`: "'For the weighing: no boots, no watches, no rings.' I don't have time for no boots."
- `small_scale`: "It's the size of a dinner plate. It reads in grams. The kitchen must have sent it."

**Armory and supply closet**
- `storage`: "The rack's full. They're handing them in. A tag on every one."
- `supplies`: "One mitten on the shelf. It'd fit my thumb."

**Chapel and memorial wall**
- **CHAPLAIN LUSK:** "No list from the Third this morning. So I rang them. It rang." / **KELL:** "Lines are down." / **CHAPLAIN LUSK:** "It rang, Commander."
- `prayer_box`: "Half empty. I've never seen it go down."
- `memorial_wall`: "Nothing new. Nobody sent the names."

**Rec room**
- **PFC SHAW:** "I can't play with his cue. I keep putting it back in the case."
- `board_game`: "A button in Kamchatka, where a cannon was. It's a fair swap."
- `card_table`: "Three hands dealt, and mine."
- `arcade`: "New high score. It used to say PETE. Now it's every button at once."

**Laundry and locker room**
- **PVT. MATSUDA:** "Found my sock, sir. It was on the fence. Tied on. In a bow."
- `lost_and_found`: "It's been sorted. By size. It goes down to very small."
- `kell_locker`: "The letter's on the other side now. I moved it. I was looking for my boots."
- `locker_room`: "Three lockers standing open. They left the locks."

**Gym**
- **PETE:** "They got my lock off. Didn't break it, sir. Solved it." / **KELL:** "It's four numbers, Pete." / **PETE:** "Exactly. It was 1953."
- `pr_board`: "'Pull-ups: 61.' No name. The chalk's down at my knee."
- `gym_mirror`: "Still got the towel on. Suits me."

**Mess hall**
- **MESS SGT. TRAN:** "Thirty-one, they say now. I made eggs for thirty-one. Nobody's told me when."
- **CPL. NGUYEN:** "My husband took the kid to the vet." / **KELL:** "So?" / **CPL. NGUYEN:** "We don't have a pet, sir."
- **LCPL. BAKER:** "We're down nine spoons, sir. Who takes a spoon?"
- `mess_trays`: "Thirty-one. The rest are stacked."
- `hot_sauce`: "The lock's off. It's lying next to the bottle, closed again."
- `menu_board`: "'Eggs.' Then a number. The number's been changed twice."
- `sit_with_others`: "They talk about the weather now. At home. It's nice, apparently."

**Barracks**
- **PFC SILVA:** "They're all one page now, the letters. Same page, near enough." / **KELL:** "You read them?" / **PFC SILVA:** "You can see it through the envelope, sir. It's mostly one word."
- `mail_sacks`: "Nine sacks. They're using a bunk."
- `read_letter`: "I didn't read it. It's one line. You can't not read one line."
- `kell_bunk`: "A dent in the pillow. It isn't mine."
- `rex_bunk`: "He's left the window open. A feather on the sill."
- `sleep`: "Three of these are stripped. They left the pillows."

**Courtyard and track**
- **LCPL. HAAS:** "I've got his lighter in my pocket and I keep asking Dunn for a light."
- **CPL. DUNN:** "Nobody's telling me anything, sir. That's never happened."
- **SGT. OKOYE:** "There's something on the bank in the mornings. Long. It runs when I run." / **KELL:** "Stray dog." / **SGT. OKOYE:** "It was playing, sir."
- `bench`: "A feather. Black. He'll want that."
- `flagpole`: "A crow on the top. It's the only thing on that pole that's all the way up."
- `bulletin_board`: "The weighing list. I'm on it. Last."
- `water_fountain`: "It's running. Nobody's near it. The button's wet."

**Motor pool and helipad**
- **SGT. PETROV:** "Humvee three runs, sir. I didn't fix it." / **KELL:** "Well, somebody did." / **SGT. PETROV:** "With a spoon, sir."
- `vehicles`: "Number three's running. Nobody's in it."
- `fuel_sign`: "'NONE.' That's the whole sign."
- `helicopter`: "They've had the seats out. Straw in the back."

**Gate**
- **CPL. HENDERSON:** "Ten cones, sir. There were eleven." / **KELL:** "Who the hell steals a cone?" / **CPL. HENDERSON:** "I didn't see a who. I saw a cone leaving."
- **PVT. DOBBS:** "Vance gave me his book. To keep, he said. I told him it's a loan. I told him I read slow."

**Patriot battery**
- **SSGT. BELL:** "Third Battalion called. Can I spare anything. I said spare what. They said anything." / **KELL:** "Tell them no." / **SSGT. BELL:** "The line was dead by then, sir."
- `patriot_launchers`: "They've all got ribbons now."

**Drone hangar**
- **GUNNY PRUITT:** "Truck came. Not my parts. Forty of something, for the river. I carried half. Light as bread."
- `hangar_bay`: "A thirteen, chalked on the floor. No bird. Just the number."

**Pump house and river**
- `pump_house`: "They've painted it. Yellow. Who paints a pump house?"
- `blankets`: "Forty blankets. Somebody can't read a size chart."
- `river`: "Shells on the gauge. Cracked open and stacked. Neat, for a river."

**Corridors**
- **PVT. KIM:** "I thought it was washcloths, sir. The slip says blankets." / **KELL:** "Typo." / **PVT. KIM:** "Forty times?"

### After ten: day 3, 00:00. Midnight.

**Ops floor**
- **LT. REX HARMON:** "I stood her back up. She was lying on her face." / **KELL:** "I saw."
- **LT. REX HARMON:** "I had a thought today, out of nowhere. I like having hands." / **KELL:** "Use them to type."
- Lt. Ortiz = "Asleep on her arms. She's turned her chair so it faces his desk."
- `desk_photo`: "She's standing again. I didn't do that."
- `sticky_note`: "'Call Ada.' There's an 'after' under it. That one's my handwriting."
- `desk_pen`: "That pen's still here. Somebody must want it back."
- `desk_pen`: "I'll ask around. When this is over."
- `vance_desk`: "The notes are back. Other people's handwriting. 'Eat.' 'Sleep.' 'You owe me five dollars.'"
- `photo_wall`: "One's been turned to the wall. I can't think who it was."
- `status_board`: "It's easier to read now. It's nearly all one color."
- `window`: "Two crows on the rail. They're facing in."

**Bathroom**
- **LT. VANCE:** "I checked the log, sir. I was keyed." / **KELL:** "I know."
- **LT. VANCE:** "You seen the stall door? I only asked once. They keep answering."
- **LT. VANCE:** "Ortiz gave me my headset back. She says it doesn't fit. It's a headset, sir."
- `stall_wall`: "Nine of them now. 'Here.' 'Here.' 'Here.' All different hands."
- `stall_wall`: "I've got a pen."
- `stall_wall`: "I've got work."
- `basin`: "Vance has the other one. He hasn't turned the tap off since I came in."

**C2 floor**
- **LT. PARK:** "I came to write it in the log, sir. 'Here.' There's no box for it." / **KELL:** "It's a log." / **LT. PARK:** "Yes, sir. I looked for a box."
- `watch_log`: "Two minutes between his line and mine. It looks longer on paper."
- `big_board`: "Twelve sets of lights. It looks like a street."
- `patriot_display`: "Clear sky. All of it. I don't trust it."

**Break room**
- `tv`: "It's midnight and it's sunny on there."
- `fridge`: "A wet hand print on the door. On the inside."
- `coffee_machine`: "Fresh pot. One cup out, on the floor. Who drinks on the floor?"
- `pete_flyer`: "The flyer's gone. Four bits of tape."
- `vending_selection`: "Two left. That's tonight."

**Comms room**
- **CPL. NGUYEN:** "It rings out. I let it ring. I've still got the tooth." / **KELL:** "They're asleep." / **CPL. NGUYEN:** "I tried the whole street, sir."
- `call_ada`: "It rang while I was standing here. I let it finish."
- `comms_log`: "Two people on it tonight. Nguyen, calling out, every ten minutes. And one calling in. I know that number."

**Briefing room**
- **THE COLONEL:** "You haven't seen me, Commander." / **KELL:** "Seen who, sir?"
- **THE COLONEL:** "The mouse is the hard one. It's the ears."
- **THE COLONEL:** "Did you call your wife?" / **KELL:** "There's a cap on calls, sir." / **THE COLONEL:** "I set the cap, Commander."
- `briefing_whiteboard`: "A frog makes six. They're in a row, like a parade. There's a space at the end."
- `briefing_room`: "Ten chairs. The one at the back is warm."

**CO's office**
- `co_desk`: "The envelope's open. He's put the thimble on it to keep it shut."

**SCIF**
- `scif`: "Two names left on the door. One's mine."
- `scif_summary`: "Yesterday's. The pages have been put in a different order. Nine's on top."

**Server room**
- **SPC. LINDQVIST:** "There's two letters under the last line. K and F. Same as on the drinks machine." / **KELL:** "Common letters." / **SPC. LINDQVIST:** "Yes, sir."
- `check_servers`: "All at once. On. Off. Like something breathing."
- `interface_rack`: "It used to answer. Now it's mostly listening."

**Medical**
- **DOC AMARI:** "I left the light on and the door open. Vance hasn't come in. Somebody's always just walking him past."
- `medical_sign`: "'Weighing complete.' Nobody weighed me."
- `small_scale`: "Somebody weighed a grape. Five grams."

**Armory and supply closet**
- `storage`: "They've locked it. From the outside. There's nobody at the desk."

**Chapel and memorial wall**
- **CHAPLAIN LUSK:** "I'm out of wall. I asked for another one. They asked me how big."
- `prayer_box`: "Empty. I suppose that's good."
- `memorial_wall`: "Sixteen pencil strokes, right at the bottom. No names. Who counts hardware?"
- `vance_jacket`: "Vance's jacket, with a note pinned to it. 'YOURS. STOP IT.'"
- `sit_and_reflect`: "The pew's warm. They've been sleeping here in turns."

**Rec room**
- **PFC SHAW:** "I let him win his cue back. You know how hard it is to lose to Vance, sir?"
- `board_game`: "The pieces are all back. Sorted by color. Nobody here is that tidy."
- `card_table`: "Two hands dealt. One's mine."
- `arcade`: "A crate in front of it. To stand on."

**Laundry and locker room**
- **PVT. MATSUDA:** "Vance left me his boots. I took them back to him. Told him they pinch." / **KELL:** "Do they?" / **PVT. MATSUDA:** "No, sir."
- `lost_and_found`: "Two rings and a pair of glasses. With tags. Nobody lost those."
- `kell_locker`: "Two letters now. The new one's thick. It's got a site stamp on it, and mud."
- `locker_room`: "Nine open now. I can hear my own boots."
- `laundry`: "My shirt's been washed. And folded very small."

**Gym**
- `pr_board`: "Pete's put a question mark next to the 61. And a ruler."
- `gym_mirror`: "The towel's gone. I look like my ID photo."

**Mess hall**
- **MESS SGT. TRAN:** "I put the trays away. I do it at night so nobody has to watch."
- **MESS SGT. TRAN:** "There's a hand print in the butter. Five fingers. This big." / **KELL:** "Kids." / **MESS SGT. TRAN:** "On a base?"
- `mess_trays`: "All stacked. One's still out. Tran must have missed it."
- `hot_sauce`: "'WHOEVER YOU ARE: IT IS VERY HOT. P.' He's left a glass of milk."
- `sit_with_others`: "Nobody here. I still don't want to think about home."

**Barracks**
- **PETE:** "Forty blankets, sir. I counted. I held one up." / **KELL:** "And?" / **PETE:** "It covers one knee."
- **SSGT. BELL:** "I said goodnight to them. All four. Don't write that down."
- **CPL. HENDERSON:** "Back up to eleven, sir. One of them's been washed. I'm not going to ask."
- **PFC BYRNE:** "I left it on for the others, sir. In case they can't sleep. It's very sunny."
- **PFC SILVA:** "One letter tonight. It's yours, sir. It's heavy." / **KELL:** "Put it in my locker."
- `mail_sacks`: "Nine sacks. They've been tucked in."
- `read_letter`: "The letter's gone. They've stripped the bunk."
- `kell_bunk`: "The corner's been turned down. Like a hotel."
- `rex_bunk`: "The bookmark's on the last page. It's been there since Tuesday."

**Courtyard and track**
- **LCPL. HAAS:** "I gave Vance his lighter back. Told him it leaks." / **KELL:** "Does it?" / **LCPL. HAAS:** "No, sir."
- **LCPL. HAAS:** "Dunn got leave. He didn't ask for leave. He wanted to know what you pack."
- `courtyard`: "One of them left. It used to be a crowd."
- `bench`: "Cold. Half a sandwich on it, cut very small."
- `flagpole`: "Can't see it. I can hear the rope."
- `bulletin_board`: "They changed the morale poster. Nobody on it. Just a field."
- `run`: "Something's out there already, doing laps. It isn't Okoye."

**Motor pool and helipad**
- **SGT. PETROV:** "I left out a wrench and half a sandwich. To see. One of them's gone." / **KELL:** "Which?" / **SGT. PETROV:** "The wrench, sir."
- `vehicles`: "Number three's been washed. Up to the door handle."

**Gate**
- **PVT. DOBBS:** "Six went out tonight. Leave papers, all signed." / **KELL:** "Signed by who?" / **PVT. DOBBS:** "That's the part I couldn't read, sir."
- `leave_base`: "It's open. Six of them walked out tonight. I've got work."

**Patriot battery**
- `patriot_launchers`: "Number four's got a blanket on. It's for the dew, Bell says."

**Drone hangar**
- **GUNNY PRUITT:** "There was a bolt missing off eleven. Now it's back. It's tighter than I do it." / **KELL:** "You're tired, Gunny." / **GUNNY PRUITT:** "Yes, sir. It's still tighter."
- `hangar_bay`: "A spoon's holding the wing on eleven. It's a good repair."

**Pump house and river**
- `pump_house`: "There's a door leaning on the wall, still in its plastic. There's no hole for a door."
- `blankets`: "Thirty-nine."
- `river`: "There's something out there on its back. It's looking at me. I've got work."

**Corridors**
- **PVT. KIM:** "I had to hand in my watch for the weighing. What time is it, sir?" / **KELL:** "Midnight." / **PVT. KIM:** "Thank you, sir. Which one?"

## Hints

The tricks for beating the Strait, in the order Rex gives them. Measured with the headless policy (`docs/design/strait_hints.md`): each hint raises the win rate (0, 23, 27, 37, 43, 97 percent at 30 seeds). The words below are copied from `assets/data/strait_hints.ron`, which is the source; the scene quotes it and a test checks they match. **Every slot is keyed by hint name**, so reordering is a table edit there.

The first hint teaches three tricks because no single trick wins a game: the soldiers on the beach and the missile trucks each sink five tankers on their own.

Each hint has three levels:

- **vague**: what its owner says before Rex has given it. A player who explores early gets a nudge.
- **clear**: what Rex says at the desk on the wake that gives it.
- **explicit**: what its owner says once Rex has given it. Names the controls.

The **HUD tip** is system text, not dialogue. It names the controls the policy uses and shows in the Strait once the hint has been given.

| # | Hint | Owners | Rex gives it at |
|---|---|---|---|
| 1 | `the_shore` | Pete, Dobbs, Park | `f == 1` |
| 2 | `launch_window` | Colonel | `f == 2` |
| 3 | `patriots_for_missiles` | Bell | `f == 3` |
| 4 | `guard_the_base` | Ortiz | `f == 4` |
| 5 | `swarm_aa` | Vance, Pruitt | `f == 5` |

### `the_shore`

- **clear** (Rex): "Your birds flew right over the shore. Whatever sank those tankers was standing on it. Bomb the beach. And the trucks that fired the missiles. You had airstrikes all night."
- **vague** (Pete): "Boats don't sink from the sky, sir. They sink from the beach."
- **explicit** (Pete): "Four birds to a stretch, sir. Box them, press P, click one end of the north shore, then the other. Four groups, end to end. A red cross shows up, you press B on it."
- **vague** (Dobbs): "Guy in my book says you don't hunt the missile. You hunt the truck."
- **explicit** (Dobbs): "When a missile goes up, press O and click where the trail starts. The satellite sees the truck even when it hides. Then bomb it, or call the airstrike."
- **vague** (Park): "We had airstrikes on the board the whole watch. Nobody touched them."
- **explicit** (Park): "Press X and click the launch pad. Airstrikes don't need a drone overhead. You get three, and they come back."
- **HUD tip:** SHORE: Box 4 drones, P, click two points along the north shore; make 4 groups. B on a red cross. O where a trail starts, then X on the pad.

### `launch_window`

- **clear** (Rex): "You sailed them into a shore that was still shooting. Hold them in port till it goes quiet. Then send them all."
- **vague** (Colonel): "A convoy that sails into fire has already lost, Commander."
- **explicit** (Colonel): "Don't press Enter at the start. Clear the shore. When no trail has gone up and no soldier has shown for half a minute, launch. Never later than five minutes in."
- **HUD tip:** WAIT: Don't press Enter at once. Launch when no trail or soldier has shown for 30 seconds, and by 5:00 at the latest.

### `patriots_for_missiles`

- **clear** (Rex): "The battery shot at everything that came over. Including the cheap stuff. Then the missiles came."
- **vague** (Bell): "Fourteen interceptors, sir. Nobody's making more."
- **explicit** (Bell): "Press M first thing, sir. The Patriots go to missiles only. Let the drones handle the cheap stuff."
- **HUD tip:** PATRIOTS: Press M at the start. Patriots then fire only at missiles. They don't come back.

### `guard_the_base`

- **clear** (Rex): "The suicide drones went for the base and the battery shot itself empty. Leave three birds at home."
- **vague** (Ortiz): "We all flew north. Nobody stayed home."
- **explicit** (Ortiz): "Box three drones and press G. They sit over Dubai and knock the suicide drones down before they reach the battery."
- **HUD tip:** GUARD: Box 3 drones, G. They park over Dubai and shoot down the shaheeds.

### `swarm_aa`

- **clear** (Rex): "You sent them in one at a time. Like Vance did. One AA site can kill one bird. It can't hold three. And Pruitt's got birds in the bay. Ask him."
- **vague** (Vance): "I keep thinking about how we went in."
- **explicit** (Vance): "Three birds at once, sir. Box the three nearest with a bomb ready, press B, click the red diamond."
- **vague** (Pruitt): "Two airframes in the bay, Commander. Nobody's asked for them."
- **explicit** (Pruitt): "Lose a bird, press R. I push one out. Two in the bay, and the parts come back."
- **HUD tip:** AA: Box the 3 nearest drones with a bomb ready, B on the red diamond. R rebuilds a lost drone (2 charges).

## Wake-up scenes

Every wake opens the same way: `SESSION 19/20 | Day 5 | 03:40`. *[Kell's head comes off the desk. The ops floor, night. The board is quiet. Rex at the next desk.]*

Kell's first line can follow how he lost (`dream_strait.last_loss`):

- tankers sunk: "The tankers. They were burning. Right in the lane."
- base destroyed: "They hit the base. Not the boats. The base."
- base destroyed before a tanker sailed: "They never sailed. I never let them sail."

Kell's arc across the wakes: he goes from dismissing Rex, to arguing, to listening, to asking. Nobody says so.

### Wake 1: it was all a dream (`the_shore`)

> **REX:** Kell. Hey. Kell. You were out.
> **KELL:** *(loss line)*
> **REX:** Convoy's not till 0600, Kell.
> **KELL:** ...
> **REX:** Nothing's hit us. You've been up three days.
> **KELL:** Little men on the beach. Right by the lane. Missiles out of nowhere. I flew over all of it, all night.
> **REX:** *(clear line of `the_shore`)*
> **KELL:** I'd have seen that.
> **REX:** You'd have seen it if you'd looked down.
> **KELL:** Not interested. **[OP 2026-04-06]**
> **REX:** *(to himself)* Never are.

### Wake 2 (`launch_window`)

> **REX:** You're doing it again. The twitch.
> **KELL:** *(loss line)*
> **REX:** Let me guess. You sent them the minute you sat down.
> **KELL:** I know how a convoy works, Rex.
> **REX:** Sure. You know how everything works.
> **REX:** *(clear line of `launch_window`)*
> **KELL:** ...Fine.

### Wake 3 (`patriots_for_missiles`)

> **KELL:** Ran out of Patriots. Halfway through. On drones you could knock down with a broom.
> **REX:** *(clear line of `patriots_for_missiles`)*
> **KELL:** Noted.
> **REX:** *(looks up)* Noted?

### Wake 4 (`guard_the_base`)

> **KELL:** *(loss line)*
> **REX:** Who was watching the base?
> **KELL:** The Patriots.
> **REX:** *(clear line of `guard_the_base`)*
> **KELL:** Three birds doing nothing.
> **REX:** Three birds keeping you alive.
> **KELL:** ...Three.

### Wake 5 (`swarm_aa`)

> **KELL:** They took my birds. One at a time.
> **REX:** *(clear line of `swarm_aa`)*
> **KELL:** I'm not Vance.
> **REX:** No. Vance learned it in one night.
> **KELL:** *(a long pause)* ...Threes.
> **KELL:** Anything else?
> **REX:** *(He stares at Kell.)* You've never asked me that.
> **REX:** That's everything I've got.

### Wake 6 and after (every trick told)

> **REX:** Again?
> **KELL:** Tell me again.
> **REX:** Soldiers on the beach. Launchers when they set up. Spend the airstrikes. Hold the convoy till the shore's quiet. Patriots for missiles. Three birds at home. Threes against the AA. Rebuild what you lose.
> **KELL:** Again.
> **REX:** *(the explicit line for how the last run was lost: the launch window if the base fell before they sailed, the guard if the base fell, else Pete's shore line)*

## The Kell and Pete coda

The coda plays on this map, in the break room, right after the choice in "You Are a Cat". Its script, with the operator's lines, is in `story/special_you_are_a_cat.md`. On the base it hooks into the `tv` interactable above.

## Notes for whoever builds this

- Conditions used above: `hour` ranges, `session`, `f` (Strait failures), `seen`, and persistent flags. A generic `seen` count per interactable replaces `photo_wall_seen` and `server_room_seen` in `DreamOfficeState`.
- "Sit Down and Talk" (`talk`) stays a refusal even though NPCs now speak. People talk at Kell. He doesn't sit down.
- The flag `yaac_weapon` is a placeholder name; use whatever "You Are a Cat" sets for the memetic-weapon branch.
