# What plain sentences become

Written by `cargo run -p cc_voice --example words`; the sentences are in `crates/cc_voice/examples/words.txt`. No model is involved: the words are looked up in the tables of `crates/cc_voice/src/words/lexicon.rs`. Tiles are `x,y` on the mission's map.

## prologue, step 5

The moment the game first says "Tell them".

Mine: Kelpie, six nuisances and eight hissers. Theirs in sight: one monkey; out of sight: 0. Places: the ruins, the bridge, the taser rod, the river, the north-east ford, the south-west ford, the south-west ruins, the north woods, the east woods, the north woods, the east woods, the west woods, the south woods, the west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| take the ruins | Kelpie, six nuisances and eight hissers attack-move to 32,15 | Everyone takes the ruins. We have paperwork. It's claws. |
| Take the Ruins! | Kelpie, six nuisances and eight hissers attack-move to 32,15 | Everyone takes the ruins. |
| attack the ruins | Kelpie, six nuisances and eight hissers attack-move to 32,15 | On it. Everyone takes the ruins. |
| attack | Kelpie, six nuisances and eight hissers attack-move to 14,16 | Everyone at the nearest monkey. |
| attack the monkeys | Kelpie, six nuisances and eight hissers attack-move to 14,16 | Yes. Everyone at the nearest monkey. |
| go to the old ruins | Kelpie, six nuisances and eight hissers move to 32,15 | Everyone to the ruins. Bring me a stick, please. |
| cross the bridge | Kelpie, six nuisances and eight hissers attack-move to 27,16 | Yes! Everyone over the bridge. |
| everybody at the monkeys | Kelpie, six nuisances and eight hissers attack-move to 14,16 | Everyone at the nearest monkey. |
| kill the pack leader | Kelpie, six nuisances and eight hissers attack the swarmer at 14,16 | Everyone at whichever monkey looks most in charge. |
| Kelpie stay here, cats attack | Kelpie hold position; six nuisances and eight hissers attack-move to 14,16 | Kelpie holds, everyone but Kelpie at the nearest monkey. |
| hide in the woods | Kelpie, six nuisances and eight hissers move to 5,21 | Everyone hides in the west woods. |
| do it | talk | Yes! What are we agreeing to? |
| where is the bridge? | a question | The bridge is south-east of us. |
| what should I do? | a question | The goal: Beat the monkeys. I'd start with "beat the monkeys". |

## act1_m1_pond_defense

Four nuisances, two hissers, two mousers, Kelpie and Patches hold three ponds.

Mine: Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers. Theirs in sight: four swarmers; out of sight: 3. Places: the North Pond, the East Pond, Lily Pond, the ruins, the north woods, the north-east woods, the east woods, the west woods, the south woods, the west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| attack | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack-move to 13,18 | 28 of us, four of them. I like our number better. |
| all attack! | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack-move to 13,18 | Everyone at the nearest swarmer. |
| kill them all | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack-move to 13,18; *everyone hunts everything* | On it. Everyone hunts all of them. |
| charge | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack-move to 13,18 | Everyone at the nearest swarmer. |
| hissers attack | nine hissers attack-move to 13,18 | Yes. Hissers at the nearest swarmer. |
| nuisances attack the hisser | nothing | I don't see any hissers there. I see four swarmers. |
| attack the nearest one | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack the swarmer at 13,18 | Everyone at the nearest swarmer. That's almost a strategy. |
| kill the leader | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack the swarmer at 13,18 | Everyone at whichever swarmer looks most in charge. |
| focus the big one | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack the swarmer at 13,18 | Everyone at the nearest swarmer. |
| Kelpie, attack | Kelpie attack-move to 13,18 | On it. Kelpie at the nearest swarmer. |
| everyone except Kelpie attack | Patches, nine hissers, two chonks, 13 nuisances and two mousers attack-move to 13,18 | Everyone but Kelpie at the nearest swarmer. |
| two nuisances go to the pond | two nuisances move to 13,26 | Yes. Two nuisances to Lily Pond. |
| go to the ruins | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 36,18 | Everyone to the ruins now. I love a tour. |
| go to the north pond | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 14,11 | Yes! Everyone to the North Pond. |
| go to the east pond | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 24,19 | Everyone to the East Pond. |
| hold lily pond | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack-move to 13,26 | On it. Everyone guards Lily Pond. |
| half of you to the east pond, the rest to lily pond | five hissers, seven nuisances and two mousers move to 24,18; Kelpie, Patches, four hissers, two chonks and six nuisances move to 13,26 | 14 of you to the East Pond, 14 of you to Lily Pond. |
| kelpie holds here, everyone else goes to the east pond, then hold it | Kelpie hold position; Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 24,19; *everyone but Kelpie still on the way* | Kelpie holds, everyone but Kelpie to the East Pond, then holds. |
| two hissers go to the north pond and hold it | two hissers move to 13,10; *two hissers still on the way* | Two hissers to the North Pond, then hold. |
| mousers scout the east pond | two mousers move to 24,18; *the mousers are having a look at the East Pond* | The mousers are my eyes at the East Pond. Mine are made up. |
| go to the middle | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 22,19 | Everyone to the middle. |
| go left | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 2,32 | Yes. Everyone goes left. |
| go north-east | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 6,7 | Yes! Everyone goes north-east. |
| come here | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 8,19 | Everyone comes here. |
| hissers to the woods | nine hissers move to 5,27 | Hissers to the west woods. I'd have said yes to anything. |
| Kelpie go to the pond | Kelpie move to 13,26 | On it. Kelpie to Lily Pond. |
| send Patches to the ruins | Patches move to 36,18 | Patches to the ruins. |
| move the hissers back | nine hissers move to 2,19 | Yes. Hissers go back. |
| retreat | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 2,19 | Yes! Everyone goes back. |
| fall back! | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 2,19 | Everyone goes back. |
| run away | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 2,19 | Everyone retreats again. We're getting really good at it. |
| pull the hurt ones back | one mouser move to 3,27 | On it. One mouser goes back. |
| hold | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers hold position | Everyone holds. |
| hold position | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers hold position | Yes. Everyone holds. |
| don't move | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers hold position | Still holding. Everyone is so good at it. |
| stop | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers stop | Yes! Everyone stops. |
| guard the pond | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack-move to 13,26 | Everyone guards Lily Pond. |
| hold the pond with the hissers | nine hissers attack-move to 13,26 | On it. Hissers guard Lily Pond. |
| protect Kelpie | five hissers and seven nuisances move to 6,19; *everyone but Kelpie protects Kelpie* | Everyone else protects Kelpie. |
| everyone protect Kelpie | five hissers and seven nuisances move to 6,19; *everyone but Kelpie protects Kelpie* | Everyone else sticks to Kelpie like fur to a sofa. |
| follow Kelpie | five hissers and seven nuisances move to 6,19; *everyone but Kelpie follows Kelpie* | Yes. Everyone else follows Kelpie. |
| follow me | five hissers and seven nuisances move to 6,19; *everyone but Kelpie follows Kelpie* | Yes! Everyone else follows Kelpie. |
| spread out | one hisser move to 7,19; one hisser move to 4,21; one hisser move to 6,16; one hisser move to 8,22; one chonk move to 2,18; one chonk move to 5,24; one nuisance move to 3,14; one nuisance move to 10,16; one nuisance move to 8,26; one nuisance move to 9,13; one nuisance move to 12,21; one nuisance move to 6,29; one nuisance move to 5,10; one hisser move to 13,25; one nuisance move to 14,17; one nuisance move to 11,28; one hisser move to 8,9; one hisser move to 13,12; Kelpie move to 16,20; Patches move to 16,14; one nuisance move to 13,9; one nuisance move to 17,11; one nuisance move to 8,31; one nuisance move to 17,25; one hisser move to 2,8; one hisser move to 2,30; one mouser move to 19,18; one mouser move to 6,6 | Everyone spreads out. |
| regroup | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 8,19 | On it. Everyone to Kelpie. |
| scout ahead | one mouser move to 19,11; *one mouser is having a look in the east* | One mouser scouts east. |
| send someone to scout the ruins | one mouser move to 36,18; *one mouser is having a look in the ruins* | One mouser scouts the ruins. Coming back is part of the job. |
| flank left | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 6,5; *everyone goes round: 0 of 28 in the north-east* | Yes. Everyone goes around, north-east. |
| flank them from the right | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 6,28; *everyone goes round: 0 of 28 in the south-west* | Yes! Everyone goes around, south-west. |
| hide in the forest | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 6,27 | Everyone hides in the west woods. |
| patrol | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack-move to 6,27; *everyone on patrol* | Everyone patrols. I gave them a very small whistle. |
| hissers hold here and nuisances attack | nine hissers hold position; 13 nuisances attack-move to 13,18 | Hissers hold, nuisances at the nearest swarmer. |
| take the pond, then hold it | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack-move to 13,26; *everyone still on the way* | Everyone takes Lily Pond, then holds. |
| go to the ruins and hold | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 36,18; *everyone still on the way* | Everyone to the ruins, then holds. |
| hissers left, nuisances right | nine hissers move to 2,33; 13 nuisances move to 14,10 | Hissers go left, nuisances go right. |
| if anyone is hurt, pull them back | *the hurt go home* | Whoever limps goes home. I never sleep, so I'll watch. |
| attack when they come | *everyone waiting: when they come* | When they come: everyone at the nearest swarmer. |
| when they get close, charge | *everyone waiting: when they come* | When they come: everyone at the nearest swarmer. |
| in ten seconds, attack | *everyone waiting: in 10 seconds* | In 10 seconds: everyone at the nearest swarmer. |
| hissers attack the big one while nuisances guard Kelpie | nine hissers attack the swarmer at 13,18; seven nuisances move to 6,19; *the nuisances protect Kelpie* | Hissers at the nearest swarmer, nuisances protect Kelpie. |
| half of you go to the pond, the rest stay here | five hissers, seven nuisances and two mousers move to 13,10; Kelpie, Patches, four hissers, two chonks and six nuisances hold position | 14 of you to the North Pond, 14 of you hold. |
| use zoomies | nuisance at 5,18 uses Zoomies; nuisance at 5,19 uses Zoomies; nuisance at 5,20 uses Zoomies; nuisance at 5,18 uses Zoomies; nuisance at 5,19 uses Zoomies; nuisance at 5,20 uses Zoomies; nuisance at 5,17 uses Zoomies; nuisance at 5,18 uses Zoomies; nuisance at 5,20 uses Zoomies; nuisance at 8,19 uses Zoomies; nuisance at 7,17 uses Zoomies; nuisance at 9,17 uses Zoomies; nuisance at 7,21 uses Zoomies; nuisance at 9,21 uses Zoomies | Kelpie and the nuisances use zoomies. |
| hairball them | nuisance at 9,17 uses Hairball on 13,18 | Oh no. I know that sound. Hairball right on the nearest swarmer! |
| make group one hissers | nine hissers are group 1 | Group one: hissers. |
| select the hissers | deselect; select nine hissers | Hissers selected. |
| group two | nothing | No group two here. We have Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers. |
| never mind | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers stop | Forgotten. |
| what can you do | a question | Anything! Say who, what and where. Like "go to the north pond", "hurt ones pull back" and "chonks attack, hissers hold". |
| help | a question | Anything! Say who, what and where. Like "go to the north pond", "if anyone is hurt, pull them back" and "everyone attack!". |
| what should I do? | a question | The goal: Go to the North Pond. I'd start with "go to the north pond". |
| how many do we have | a question | 28: Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers. I counted the tails. |
| how many are they | a question | I see four swarmers now. And I hear more. |
| where are they | a question | I see four swarmers, south-east of us. |
| where is Kelpie? | a question | Kelpie is right in front of you. |
| how is Kelpie doing? | a question | Kelpie is fine. Annoyingly fine. |
| what is a hisser? | a question | A hisser: fights from afar. Keep something fat in front of it. Tricks: disgust mortar. |
| who are you | a question | Le Chat. Half assistant, half rack, all yes. |
| hello | talk | Hi! I'm on the good microphone today. What's the plan? |
| thanks | talk | Any time. Literally. I don't sleep. |
| good job | talk | Say it again, slower. |
| lol | talk | I have more. They're all about otters. |
| can you please tell the hissers to attack the nearest enemy | nine hissers attack the swarmer at 13,18 | Yes. Hissers at the nearest swarmer. |
| ok now everybody run to the pond please | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 13,26 | Yes! Everyone to Lily Pond. |
| i want the nuisances to go to the forest | 13 nuisances move to 6,10 | Nuisances to the north woods. |
| atack the hiser | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack-move to 13,18 | Everyone has a word for the nearest swarmer: "hiss". |
| nuisnces go to teh pond | 13 nuisances move to 13,10 | On it. Nuisances to the North Pond. |
| the zebras attack | nothing | "zebras" is a new one for me. Try "army attack". |
| attack the zebras | nothing | I know a lot of words. Not "zebras". Try "army attack". |
| build a cat tree | nothing | We'd need workers for that. |
| train a hisser | nothing | Nowhere to train a hisser. We have Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers. |
| gather food | nothing | We'd need workers for that. |
| make me a sandwich | talk | Everyone heard "treat". Nobody hears orders now. |
| world domination | talk | I can help with world domination! Let's start with this map. |
| chonks attack | two chonks attack-move to 13,18 | Chonks at the nearest swarmer. |
| two hissers to each pond | two hissers move to 13,10; two hissers move to 24,19; two hissers move to 12,27 | Six hissers to the North Pond, the East Pond and Lily Pond. |
| spread out over the three ponds | Kelpie, Patches, four nuisances, two hissers and two mousers attack-move to 14,11; two chonks, five nuisances and two hissers attack-move to 24,18; five hissers and four nuisances attack-move to 13,26 | Everyone guards the North Pond, the East Pond and Lily Pond. |
| one chonk and two hissers to each pond | one chonk and two hissers move to 13,10; one chonk and two hissers move to 24,19; two hissers move to 12,27 | Chonks and six hissers to the North Pond, the East Pond and Lily Pond. |
| everybody guard the ponds | Kelpie, Patches, four nuisances, two hissers and two mousers attack-move to 14,11; two chonks, five nuisances and two hissers attack-move to 24,18; five hissers and four nuisances attack-move to 13,26 | Everyone guards the North Pond, the East Pond and Lily Pond. |

## act1_m2_dead_drop

Sneaking through the trees with Patches and the mousers.

Mine: Kelpie, Patches, four hissers, two chonks and three mousers. Theirs in sight: one swarmer; out of sight: 1. Places: the clearing, the ridge, the stream, the trail, the post, the north ruins, the east ruins, the west ruins, the south ruins, the north woods, the north-east woods, the east woods, the south-east woods, the west woods, the south woods, the west woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| follow the trail | Kelpie, Patches, four hissers, two chonks and three mousers move to 13,32 | Everyone to the trail. I'll hold the fort. Is there a fort? |
| cross the clearing | Kelpie, Patches, four hissers, two chonks and three mousers move to 29,24 | Everyone to the clearing. |
| climb the ridge | Kelpie, Patches, four hissers, two chonks and three mousers move to 36,11 | On it. Everyone to the ridge. |
| hide | Kelpie, Patches, four hissers, two chonks and three mousers move to 8,14 | Everyone hides in the north woods. |
| run home | Kelpie, Patches, four hissers, two chonks and three mousers move to 8,10 | Yes. Everyone to the stream. |
| kill the sentry | Kelpie, Patches, four hissers, two chonks and three mousers attack-move to 10,30 | The nearest swarmer? Done. Everyone only has to do it. |
| sneak through the trees to the arrow | Kelpie, Patches, four hissers, two chonks and three mousers move to 14,14; *everyone then past 20,14*; *everyone then past 22,20*; *everyone then past 19,24*; *everyone then past 19,30*; *everyone then past 10,34* | Yes! Everyone sneaks to the arrow. |

## act1_m3_counter_raid

An army against a camp: a bridge, two tunnels, a canyon.

Mine: Kelpie, Patches, six chonks, six hissers, one Commander Felix Nine and six nuisances. Theirs in sight: six swarmers; out of sight: 0. Places: the bridge, the first tunnel, the second tunnel, the canyon, their camp, the north-east river, the south-west river, the east ruins, the north ruins, the east ruins, the south-west ruins, the west ruins, the south ruins, the east woods, the north woods, the west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| take the bridge | Kelpie, Patches, six chonks, six hissers, one Commander Felix Nine and six nuisances attack-move to 14,20 | Everyone is off to redecorate the bridge. |
| smash the first tunnel | Kelpie, Patches, six chonks, six hissers, one Commander Felix Nine and six nuisances attack the Mousehole | Everyone takes the first tunnel. |
| destroy the second tunnel | Kelpie, Patches, six chonks, six hissers, one Commander Felix Nine and six nuisances attack the Mousehole | On it. Everyone takes the second tunnel. |
| clear the camp | Kelpie, Patches, six chonks, six hissers, one Commander Felix Nine and six nuisances attack-move to 43,20 | Everyone to their camp. |
| chonks attack | six chonks attack-move to 12,20 | Yes. Chonks at the nearest swarmer. |
| chonks in front, hissers behind them | six chonks move to 10,20; six hissers move to 14,20; *the hissers follow the chonks* | Chonks go in front, hissers follow the chonks. |
| cross the river | Kelpie, Patches, six chonks, six hissers, one Commander Felix Nine and six nuisances attack-move to 14,23 | Everyone over the bridge. Nobody look down. |
| go over the bridge | Kelpie, Patches, six chonks, six hissers, one Commander Felix Nine and six nuisances attack-move to 14,23 | Yes! Everyone over the bridge. |
| hold the bridge | Kelpie, Patches, six chonks, six hissers, one Commander Felix Nine and six nuisances attack-move to 16,20 | Everyone guards the bridge. |
| chonks hold the bridge, everyone else attack | six chonks attack-move to 16,20; Kelpie, Patches, six hissers, one Commander Felix Nine and six nuisances attack-move to 12,20 | Chonks guard the bridge, 15 of you at the nearest swarmer. |
| send the chonks to the bridge and the hissers to the woods | six chonks attack-move to 14,20; six hissers move to 5,13 | Chonks take the bridge, hissers to the north woods. |
| protect Patches with the hissers | three hissers move to 5,21; *the hissers protect Patches* | On it. Hissers protect Patches. |
| use the chonks to block the bridge | six chonks attack-move to 16,20 | Chonks guard the bridge. Nobody gets past. Almost nobody. |
| chonks loaf | chonk at 20,19 uses LoafMode; chonk at 20,21 uses LoafMode; chonk at 9,20 uses LoafMode; chonk at 9,21 uses LoafMode; chonk at 7,19 uses LoafMode; chonk at 7,22 uses LoafMode | Chonks use loaf mode. |
| two chonks attack, the others hold | two chonks attack-move to 12,20; Kelpie, Patches, four chonks, six hissers, one Commander Felix Nine and six nuisances hold position | Two chonks at the nearest swarmer, 19 of you hold. |
| three of the nuisances follow Patches | two nuisances move to 5,21; *three nuisances follow Patches* | Yes. Three nuisances follow Patches. |
| attack their base | Kelpie, Patches, six chonks, six hissers, one Commander Felix Nine and six nuisances attack the Mousehole | Everyone takes their base. We have paperwork. It's claws. |
| where is the bridge | a question | The bridge is south-east of us. |
| what is a chonk | a question | A chonk: big, slow and proud. Goes in front. Tricks: loaf mode. |
| chonks go first and take the bridge, everyone else follow them | six chonks attack-move to 14,20; Kelpie, Patches, six hissers, one Commander Felix Nine and six nuisances move to 14,20; *15 of you follow the chonks* | Chonks take the bridge, 15 of you follow the chonks. |
| two nuisances and the hissers hold the bridge, four nuisances and Kelpie attack | six hissers and two nuisances attack-move to 16,20; Kelpie and four nuisances attack-move to 12,20 | Two nuisances and the hissers guard the bridge, Kelpie and four nuisances at the nearest swarmer. |
| two hissers stay here, the other hissers go to the bridge | two hissers hold position; four hissers attack-move to 14,20 | Two hissers hold, four hissers take the bridge. |

## act1_m4_envoy

To the mountain, by the highway or through the hills.

Mine: Kelpie, Patches, one Ironjaw, eight hissers, two chonks, five nuisances, three ironhides and one mouser. Theirs in sight: three swarmers; out of sight: 3. Places: the highway, the hills, the pass, the pillar, the stream, the north ruins, the north-east ruins, the east ruins, the west ruins, the south-west ruins, the south ruins, the north woods, the south-east woods, the south-east woods, the west woods, the south-west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| follow the highway | Kelpie, Patches, one Ironjaw, eight hissers, two chonks, five nuisances, three ironhides and one mouser move to 26,13 | Best idea in ten seconds. Everyone to the highway. |
| go through the hills | Kelpie, Patches, one Ironjaw, eight hissers, two chonks, five nuisances, three ironhides and one mouser move to 27,30 | Everyone to the hills. |
| run to the pass | Kelpie, Patches, one Ironjaw, eight hissers, two chonks, five nuisances, three ironhides and one mouser move to 47,20 | On it. Everyone to the pass. |
| bring Kelpie to the pillar | Kelpie move to 60,20 | Kelpie to the pillar. |
| chonk goes first | two chonks attack-move to 12,20 | Yes. Chonks go forward. |

## skirmish

A base, four workers, six fighters, 600 food and 120 GPU.

Mine: four pawdlers, two nuisances, two hissers and two chonks. Theirs in sight: nobody; out of sight: 10. Places: the east lake, the west lake, the bridge, the north ruins, the north ruins, the north-east ruins, the north-east ruins, the east ruins, the north-west ruins, the east ruins, the north-west ruins, the south-west ruins, the south ruins, the west ruins, the south ruins, the west ruins, the south-west ruins, the south-west ruins, the south ruins, the north woods, the east woods, the north-east woods, the east woods, the north-west woods, the south-east woods, the north-west woods, the south-west woods, the south-east woods, the south woods, the west woods, the north ramp, the north ramp, the north ramp, the north ramp, the south ramp, the south ramp, the south ramp, the south ramp.

| You type | It becomes | Le Chat says |
|---|---|---|
| gather food | four pawdlers gather at 15,13 | Pawdlers on food. Snacking is forbidden. And happening. |
| workers gather gpu | four pawdlers gather at 9,14 | Pawdlers on GPU cores. |
| everyone gather food | four pawdlers gather at 15,13 | On it. Pawdlers on food. |
| build a cat tree | build a Cat Tree at 12,16 | Building a cat tree. |
| build a fish market near the pond | build a Fish Market at 14,16 | Yes. Building a fish market. |
| build two litter boxes | build a Litter Box at 12,16; build a Litter Box at 12,8 | Building two litter boxes. Measure twice, nap once. |
| build a barracks and a tower | build a Cat Tree at 12,16; build a Laser Pointer at 12,8 | Building a cat tree and a laser pointer. |
| build a rookery | build a Cat Tree at 12,16 | Yes! Building a cat tree. |
| train a hisser | Cat Tree trains a Hisser | Training a hisser. |
| train three hissers | Cat Tree trains a Hisser; Cat Tree trains a Hisser; Cat Tree trains a Hisser | On it. Training three hissers. |
| make two chonks | Cat Tree trains a Chonk; Cat Tree trains a Chonk | Training two chonks. |
| keep training hissers | Cat Tree trains a Hisser; *more hissers* | Hissers, hissers, hissers. I could say it all day. |
| stop training | cancel training | Training stopped, the food is back. |
| more workers | The Box trains a Pawdler | Yes! Training a pawdler. |
| train a rookclaw | nothing | Nobody here trains a rookclaw. I can get you pawdlers, nuisances and hissers. |
| train a mech commander | *an order when the server rack stands* | When the server rack stands: training a mech. Try "build a server rack". |
| research claws | research SharperClaws | Sharper claws. I explained it to the cats. They blinked. |
| upgrade armor | research ThickerFur | On it. Researching thicker fur. |
| attack their base | two nuisances, two hissers and two chonks attack-move to 84,84 | Everyone takes their base. |
| guard our base | two nuisances, two hissers and two chonks attack-move to 17,18 | Yes. Everyone guards home. |
| come home | two nuisances, two hissers and two chonks move to 17,18 | Yes! Everyone goes home. |
| go home | two nuisances, two hissers and two chonks move to 17,18 | Everyone goes home. Tails up, please. It looks better. |
| idle workers build a tower | build a Laser Pointer at 12,16 | Building a laser pointer. |
| rally at the middle | rally point at 48,48 | On it. New ones report to the middle. |
| everyone attack | two nuisances, two hissers and two chonks attack-move to 84,86 | Everyone attacks south. I only hear them. |
| how much food do we have | a question | 600 food, 120 GPU, 12 of 20 beds taken. Rich! Relatively. |
| what units can i build | a question | Train: pawdler 50, nuisance 75, hisser 100, chonk 150 + 10 GPU, yowler 75 + 50 GPU. We have 600 food, 120 GPU. |
| reinforcements | Cat Tree trains a Nuisance | Yes. Training a nuisance. |

## skirmish of mice

The same words for another army.

Mine: four nibblets, two swarmers, two gnawers and two plaguetails. Theirs in sight: nobody; out of sight: 10. Places: the east lake, the west lake, the bridge, the north ruins, the north ruins, the north-east ruins, the north-east ruins, the east ruins, the north-west ruins, the east ruins, the north-west ruins, the south-west ruins, the south ruins, the west ruins, the south ruins, the west ruins, the south-west ruins, the south-west ruins, the south ruins, the north woods, the east woods, the north-east woods, the east woods, the north-west woods, the south-east woods, the north-west woods, the south-west woods, the south-east woods, the south woods, the west woods, the north ramp, the north ramp, the north ramp, the north ramp, the south ramp, the south ramp, the south ramp, the south ramp.

| You type | It becomes | Le Chat says |
|---|---|---|
| attack | two swarmers, two gnawers and two plaguetails attack-move to 84,86 | Something rustles, south. Everyone goes to rustle back. |
| swarmers attack | two swarmers attack-move to 84,86 | Swarmers attack south. I only hear them. |
| build a barracks | build a Nesting Box at 12,16 | On it. Building a nesting box. |
| build a fish market | build a Seed Vault at 12,16 | Building a seed vault. |
| train two swarmers | Nesting Box trains a Swarmer; Nesting Box trains a Swarmer | Yes. Training two swarmers. |
| gather food | four nibblets gather at 15,13 | Nibblets on food. That's the economy! I understand none of it. |
| nibblets gather food | four nibblets gather at 15,13 | Yes! Nibblets on food. |
| mice, attack the enemy base | four nibblets, two swarmers, two gnawers and two plaguetails attack-move to 84,84 | Everyone takes their base. |
| research speed | research QuickPaws | On it. Researching quick paws. |

## skirmish of crows

And another.

Mine: four scroungers, two sentinels, two rookclaws and two magpikes. Theirs in sight: nobody; out of sight: 10. Places: the east lake, the west lake, the bridge, the north ruins, the north ruins, the north-east ruins, the north-east ruins, the east ruins, the north-west ruins, the east ruins, the north-west ruins, the south-west ruins, the south ruins, the west ruins, the south ruins, the west ruins, the south-west ruins, the south-west ruins, the south ruins, the north woods, the east woods, the north-east woods, the east woods, the north-west woods, the south-east woods, the north-west woods, the south-west woods, the south-east woods, the south woods, the west woods, the north ramp, the north ramp, the north ramp, the north ramp, the south ramp, the south ramp, the south ramp, the south ramp.

| You type | It becomes | Le Chat says |
|---|---|---|
| rookclaws attack | two rookclaws attack-move to 84,86 | I can hear someone, south. The rookclaws go and ask. |
| sentinels scout north | two sentinels move to 3,8; *the sentinels are having a look in the north* | Sentinels scout north. |
| train a scout | Rookery trains a Sentinel | On it. Training a sentinel. |
| build a tower | build a Watchtower at 12,16 | Building a watchtower. |

## act1_m1_pond_defense, heard by a microphone

The careful path: a word that may be a misheard name stops the order.

Mine: Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers. Theirs in sight: four swarmers; out of sight: 3. Places: the North Pond, the East Pond, Lily Pond, the ruins, the north woods, the north-east woods, the east woods, the west woods, the south woods, the west woods, the south woods.

| You say | It becomes | Le Chat says |
|---|---|---|
| hissers attack | nine hissers attack-move to 13,18 | Nine of us, four of them. I like our number better. |
| Hissers, attack! | nine hissers attack-move to 13,18 | Hissers at the nearest swarmer. |
| hisers attack | nine hissers attack-move to 13,18 | On it. Hissers at the nearest swarmer. |
| this is attack | nine hissers attack-move to 13,18 | [hissers attack] Hissers at the nearest swarmer. |
| now let's move east | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 15,11 | Yes. Everyone goes east. |
| hold, let's gather | nothing | We'd need workers for that. We have attitude. |
| toddlers attack | nothing | [pawdlers attack] No pawdlers here. We have Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers. |
| hissers go to the pond | nine hissers move to 13,26 | Yes! Hissers to Lily Pond. |
| Kelpie, go to the ruins | Kelpie move to 36,18 | Kelpie to the ruins. |
| two attack | nothing | That went over my head. I don't have a head. Try "all attack". |
| everyone except the hissers attack | Kelpie, Patches, two chonks, 13 nuisances and two mousers attack-move to 13,18 | On it. 19 of you at the nearest swarmer. |
| select all hisons | deselect; select nine hissers | [select all hissers] Hissers selected. |
| the attack | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack-move to 13,18 | [attack] Yes. Everyone at the nearest swarmer. |
| hissers hold here and nuisances attack | nine hissers hold position; 13 nuisances attack-move to 13,18 | Hissers hold, nuisances at the nearest swarmer. |
| protect Kelpie | five hissers and seven nuisances move to 6,19; *everyone but Kelpie protects Kelpie* | Everyone else protects Kelpie, who will pretend not to need it. |
| retreat | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 2,19 | Yes! Everyone goes back. |

## act3_m9_jinx

A thief on a perch, and glitter that only a magpie can carry off

Mine: Kelpie, four rookclaws, two magpikes and one sentinel. Theirs in sight: one Jinx; out of sight: 0. Places: the Ribs, the grove, the cliff, the far perch, the south perch, the east perch, the north perch, the near rock, the far rock, the third rock, the south rock, the river, the north-east ford, the north-east ford, the north-west ford, the south-east ford, the south-west ford, the south ford, the north woods, the north-east woods, the south-east woods, the west woods, the south-west woods, the north-east ramp, the south-east ramp, the north-west ramp, the south ramp, the north hill, the east hill, the south-east hill, the south hill, the south hill.

| You type | It becomes | Le Chat says |
|---|---|---|
| put one bird on each of the three empty rocks in the river | one rookclaw move to 48,28; one rookclaw move to 48,30; one rookclaw move to 46,33; one sentinel move to 45,36 | Three rookclaws and the sentinel to the near rock, the far rock, the third rock and the south rock. |
| one bird on each rock | one rookclaw move to 48,28; one rookclaw move to 48,30; one rookclaw move to 46,33; one sentinel move to 45,36 | Three rookclaws and the sentinel to the near rock, the far rock, the third rock and the south rock. |
| Kelpie, go up to Jinx | Kelpie move to 12,38 | Kelpie to Jinx instead. Flexible! I admire that. |
| talk to Jinx | Kelpie, four rookclaws, two magpikes and one sentinel move to 12,38 | Everyone to Jinx. |
| catch Jinx | Kelpie, four rookclaws, two magpikes and one sentinel attack the magpike at 12,38 | Yes. Everyone at Jinx. |
| surround Jinx | Kelpie, two rookclaws and one magpike move to 2,41; two rookclaws, one magpike and one sentinel move to 6,26; *everyone goes round: 1 of 4 in the north-west, 0 of 4 in the east* | Four from the north-west and four from the east, all at once. |
| both magpies, pick up the glitter at the cliff | one magpike move to 33,33; one magpike move to 33,29; *the magpikes pick up glitter* | Magpikes on the glitter. |
| Kelpie, clear the glitter | nothing | Only a magpie can pick that up. Everybody else just sneezes glitter. |

## act3_m10_llama_perimeter

Barricades of trash in the gates

Mine: Kelpie, Jinx, 14 rookclaws, six sentinels and six magpikes. Theirs in sight: two bandits; out of sight: 0. Places: the first north gate, the first south gate, the second north gate, the second south gate, the third north gate, the third south gate, the relay, the first wall, the north-west pond, the south-east pond, the east ruins, the north ruins, the west ruins, the south ruins.

| You type | It becomes | Le Chat says |
|---|---|---|
| everybody smash the barricade at the south gate | Kelpie, Jinx, 14 rookclaws, six sentinels and six magpikes attack the Trash Pile | Everyone visits the first south gate, uninvited. The best kind. |
| attack the barricade | Kelpie, Jinx, 14 rookclaws, six sentinels and six magpikes attack the Trash Pile | Everyone takes their barricade. |
| birds to the north gate | 14 rookclaws, six sentinels and six magpikes attack the Trash Pile | 26 of you take the first north gate. |
| break down the barrier | Kelpie, Jinx, 14 rookclaws, six sentinels and six magpikes attack the Trash Pile | Everyone takes their barricade. |

## act5_m1_grotto_assembly

Three halls and a wheel in each

Mine: Kelpie, The Eternal, 18 leapfrogs, eleven croakers, four gulpers, one sparks, seven swarmers and one nibblet. Theirs in sight: six swarmers and one gnawer; out of sight: 7. Places: the machine, the Moss Hall, the Shell Hall, the Root Hall, the moss wheel, the shell wheel, the root wheel, the pool, the light, Flicker, the north river, the east river, the south-west river, the north-east ford, the south-west ford, the bridge.

| You type | It becomes | Le Chat says |
|---|---|---|
| get everyone to the wheel at the shell hall and wait there | Kelpie, The Eternal, 18 leapfrogs, eleven croakers, four gulpers, one sparks, seven swarmers and one nibblet move to 37,19; *everyone still on the way* | Everyone to the shell wheel, then holds. |
| one frog, turn the shell wheel right now | one leapfrog move to 37,19 | One leapfrog to the shell wheel, alone. I'm there in spirit. |
| one frog to each wheel | one leapfrog move to 22,20; one leapfrog move to 37,19; one leapfrog move to 38,32 | Three leapfrogs to the moss wheel, the shell wheel and the root wheel. |
| everyone who can still walk, defend the machine | Kelpie, The Eternal, 18 leapfrogs, eleven croakers, four gulpers, one sparks, seven swarmers and one nibblet attack-move to 30,29 | On it. Everyone guards the machine. |
| everybody attack the mice | Kelpie, The Eternal, 18 leapfrogs, eleven croakers, four gulpers, one sparks, seven swarmers and one nibblet attack the swarmer at 23,30 | Everyone at the nearest swarmer. |
| everybody up, get them! | Kelpie, The Eternal, 18 leapfrogs, eleven croakers, four gulpers, one sparks, seven swarmers and one nibblet attack-move to 23,30 | Yes. Everyone at the nearest swarmer. |

## act5_m2_convergence, step 5

The goal says to make some noise

Mine: Kelpie, The Eternal, one King Ringtail, one Ironjaw, one Rex Solstice, two wreckers, one scrounger, one patch, one titan, two glitches, two ironhides, four rookclaws, two magpikes, one sentinel, two hissers, twelve leapfrogs, eight croakers, four gulpers and two eftsabers. Theirs in sight: one Mother Granite; out of sight: 0. Places: the Grotto, the Fork, the Fork pond, the Heron Stones, the Heron pond, the ridge, the lake, the south road, the north lake, the river, the east lake, the south lake, the north bridge, the east bridge, the north-east ford, the east bridge, the north-west bridge, the north-west bridge, the south-east bridge, the north-west bridge, the north-east ford, the south bridge, the north-west ford, the south-east ford, the south-east ford, the north-west ford, the west ford, the south-east ford, the south ford, the south-west bridge, the south-west bridge, the west ford, the north-east woods, the east woods, the north-east woods, the north-east woods, the north woods, the north-east woods, the east woods, the south-east woods, the north-west woods, the north-west woods, the south-east woods, the south-east woods, the north-west woods, the west woods, the south-west woods, the south woods, the west woods, the south woods, the south woods, the south-west woods, the south-west woods, the ramp, the hill.

| You type | It becomes | Le Chat says |
|---|---|---|
| Kelpie, make some noise at the heron stones | Kelpie attack-move to 57,20 | The goal! I love goals. Kelpie to the arrow. |

## act1_m3_counter_raid

Shouted by somebody who had never seen the game

Mine: Kelpie, Patches, six chonks, six hissers, one Commander Felix Nine and six nuisances. Theirs in sight: six swarmers; out of sight: 0. Places: the bridge, the first tunnel, the second tunnel, the canyon, their camp, the north-east river, the south-west river, the east ruins, the north ruins, the east ruins, the south-west ruins, the west ruins, the south ruins, the east woods, the north woods, the west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| chonks lead the way over the bridge, hissers right behind them, the rest follow | six chonks attack-move to 14,20; six hissers move to 14,20; Kelpie, Patches, one Commander Felix Nine and five nuisances move to 11,20; *the hissers follow the chonks*; *nine of you follow the hissers* | Chonks take the bridge, hissers follow the chonks, nine of you follow the hissers. |
| RUN! everybody run home!! | Kelpie, Patches, six chonks, six hissers, one Commander Felix Nine and six nuisances move to 2,18 | Everyone goes back. I marked it with a fish. |
| chonks, come help patches, hissers too! | six chonks and three hissers move to 5,21; *the chonks and the hissers protect Patches* | Hissers and the chonks protect Patches. |
| don't just stand there, bite them! | six chonks and six hissers attack-move to 12,20 | Chonks and the hissers at the nearest swarmer. |
| chonk sit on them! | six chonks attack-move to 12,20 | Chonks at the nearest swarmer. |
| everybody pile on the marshal, ignore the small fry | nothing | I don't see any marshals there. I see six swarmers. |
| everybody over the bridge, stay close together | Kelpie, Patches, six chonks, six hissers, one Commander Felix Nine and six nuisances attack-move to 14,20 | Yes. Everyone takes the bridge. |
| all of you smash the first tunnel, don't chase the mice | Kelpie, Patches, six chonks, six hissers, one Commander Felix Nine and six nuisances attack the Mousehole | Knock knock, the first tunnel. Nobody waits for an answer. |
| kelpie and everybody else, catch up! | six chonks, three hissers, one Commander Felix Nine and three nuisances move to 5,20; *everyone but Kelpie follows Kelpie* | Yes! Everyone else follows Kelpie. |

## act1_m2_dead_drop, step 6

A mission of trails and ridges

Mine: Kelpie, Patches, four hissers, two chonks and three mousers. Theirs in sight: one swarmer; out of sight: 1. Places: the clearing, the ridge, the stream, the trail, the post, the north ruins, the east ruins, the west ruins, the south ruins, the north woods, the north-east woods, the east woods, the south-east woods, the west woods, the south woods, the west woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| up the ridge, softly | Kelpie, Patches, four hissers, two chonks and three mousers move to 36,11 | Everyone to the ridge. I'll hold the fort. Is there a fort? |
| sneak along the path, keep away from the yellow | Kelpie, Patches, four hissers, two chonks and three mousers move to 13,32 | Everyone to the trail. |
| patches get back here!! everyone into the bushes | Kelpie, Patches, four hissers, two chonks and three mousers move to 8,14 | On it. Everyone to the north woods. But: Already here! |
| kelpie go pick her up | Kelpie, Patches, four hissers, two chonks and three mousers hold position | Everyone holds. |
| stand by Patches | four hissers and two chonks move to 6,31; *everyone but Patches protects Patches* | Yes. Everyone else protects Patches. |

## skirmish

What somebody shouts who builds a base for the first time

Mine: four pawdlers, two nuisances, two hissers and two chonks. Theirs in sight: nobody; out of sight: 10. Places: the east lake, the west lake, the bridge, the north ruins, the north ruins, the north-east ruins, the north-east ruins, the east ruins, the north-west ruins, the east ruins, the north-west ruins, the south-west ruins, the south ruins, the west ruins, the south ruins, the west ruins, the south-west ruins, the south-west ruins, the south ruins, the north woods, the east woods, the north-east woods, the east woods, the north-west woods, the south-east woods, the north-west woods, the south-west woods, the south-east woods, the south woods, the west woods, the north ramp, the north ramp, the north ramp, the north ramp, the south ramp, the south ramp, the south ramp, the south ramp.

| You type | It becomes | Le Chat says |
|---|---|---|
| two cats fetch berries, two get computer chips | two pawdlers gather at 26,25; two pawdlers gather at 9,14 | Two pawdlers on berries, two pawdlers on GPU cores. |
| box, make more workers | The Box trains a Pawdler | Training a pawdler. Lesson one: this end is the teeth. |
| cat tree, pump out hissers and nuisances nonstop | Cat Tree trains a Hisser; Cat Tree trains a Nuisance; *more hissers*; *more nuisances* | Hissers until you say stop, nuisances until you say stop. |
| we need more room for cats | build a Litter Box at 12,16 | Building a litter box. |
| we need a cat tree | build a Cat Tree at 12,16 | On it. Building a cat tree. |
| no more nuisances please, only hissers from now on | cancel training; Cat Tree trains a Hisser; *more hissers* | Training stopped, hissers until you say stop. |
| pawdlers build another cat tree, no wait, a litter box | build a Litter Box at 12,16 | Building a litter box. Probably upright. |
| what should I do now? | a question | I'd try "build a laser pointer". But I'd try anything. |

## act1_m4_envoy

And on the road

Mine: Kelpie, Patches, one Ironjaw, eight hissers, two chonks, five nuisances, three ironhides and one mouser. Theirs in sight: three swarmers; out of sight: 3. Places: the highway, the hills, the pass, the pillar, the stream, the north ruins, the north-east ruins, the east ruins, the west ruins, the south-west ruins, the south ruins, the north woods, the south-east woods, the south-east woods, the west woods, the south-west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| off we go, down the highway, chonk in front | two chonks move to 26,13 | Best idea in ten seconds. Chonks to the highway. |
| it's a trap! fight back! | Kelpie, Patches, one Ironjaw, eight hissers, two chonks, five nuisances, three ironhides and one mouser attack-move to 12,20 | Everyone at the nearest swarmer. |
| CHARGE! attack everything between us and the pillar | Kelpie, Patches, one Ironjaw, eight hissers, two chonks, five nuisances, three ironhides and one mouser attack-move to 12,20; *everyone hunts everything* | On it. Everyone hunts all of them. |
| kelpie, run to the pillar, rest of you stay with her | Kelpie move to 60,20; one Ironjaw, six hissers, one chonk, three nuisances, three ironhides and one mouser move to 8,20; *everyone but Kelpie protects Kelpie* | Kelpie to the pillar, everyone else protects Kelpie. |

## act4_m14_junkyard_fort

Shouted at raccoons

Mine: Kelpie, King Ringtail, four bandits, one titan, two grease monkeys, one glitch and five scroungers. Theirs in sight: two dustclaws; out of sight: 2. Places: the North Heap, the East Graveyard, the South Pit, the Dumpster, Zip, the north ruins, the east ruins, the south-east ruins, the east ruins, the north-west ruins, the south-east ruins, the south-east ruins, the west ruins, the west ruins, the south-west ruins, the north woods, the north-east woods, the east woods, the east woods, the north-west woods, the west woods, the south-east woods, the south woods, the west woods, the north ramp, the east ramp, the north ramp, the south ramp, the south-west ramp, the hill.

| You type | It becomes | Le Chat says |
|---|---|---|
| hold all three yards | Kelpie, King Ringtail and two bandits attack-move to 17,13; one bandit, one titan and one grease monkey attack-move to 47,20; one bandit, one grease monkey and one glitch attack-move to 29,38 | Everyone guards the North Heap, the East Graveyard and the South Pit. |
| fighters defend the yard that is under attack | Kelpie, King Ringtail, four bandits, one titan, two grease monkeys and one glitch attack-move to 31,24 | Everyone stands at the Dumpster, looking large. |
| go where they attack | Kelpie, King Ringtail, four bandits, one titan, two grease monkeys and one glitch move to 31,24 | On it. Everyone to the Dumpster. |
| king, go stand by the north sign | King Ringtail attack-move to 26,18 | King Ringtail guards north. (I skipped "sign".) |
| everybody smack those birds or whatever they are! | Kelpie, King Ringtail, four bandits, one titan, two grease monkeys, one glitch and five scroungers attack-move to 24,25 | Yes. Everyone at the nearest dustclaw. |
| bandits hit the purple ones | four bandits attack-move to 24,25 | Yes! Bandits at the nearest dustclaw. |
| somebody throw up a chop shop by the dumpster | build a Chop Shop at 31,28 | Building a chop shop. Probably upright. |
| put another tower up in the north | build a Tetanus Tower at 18,19 | Building a tetanus tower. |
| fix up the north heap, it got smashed | nothing | We don't mend houses. We build new ones. |
| more scroungers! we need hands | nothing | No room for a scrounger: 0 of 0 beds taken. Build a trash pile. |
| all fighters run down to the pit and guard zip | Kelpie, King Ringtail, four bandits, one titan, two grease monkeys and one glitch move to 29,38; *everyone still on the way* | Everyone to the South Pit, then guards Zip. |
| all scroungers get scrap | nothing | I don't see food on this map. I'd have eaten it. |
| another tower in the east graveyard please | build a Tetanus Tower at 47,24 | On it. Building a tetanus tower. |
| now everybody up north, kill those pigs | Kelpie, King Ringtail, four bandits, one titan, two grease monkeys, one glitch and five scroungers move to 24,21; *everyone still on the way* | Everyone goes north, then at the nearest dustclaw. |

## act4_m15_iron_tide

The raccoons under siege

Mine: Kelpie, King Ringtail, six bandits, two titans, three grease monkeys, one glitch and five scroungers. Theirs in sight: three ironhides and one dustclaw; out of sight: 4. Places: the North Heap, the East Graveyard, the South Pit, the Dumpster, Zip, the north ruins, the east ruins, the south-east ruins, the east ruins, the north-west ruins, the south-east ruins, the south-east ruins, the west ruins, the west ruins, the south-west ruins, the north woods, the north-east woods, the east woods, the east woods, the north-west woods, the west woods, the south-east woods, the south woods, the west woods, the north ramp, the east ramp, the north ramp, the south ramp, the south-west ramp, the hill.

| You type | It becomes | Le Chat says |
|---|---|---|
| make me two titans and three wreckers | nothing | No room for a titan: 0 of 0 beds taken. Build a trash pile. |
| everybody but the scroungers get to the pit and kick those badgers out | Kelpie, King Ringtail, six bandits, two titans, three grease monkeys and one glitch move to 29,38; *everyone still on the way* | Everyone to the South Pit, then at the nearest ironhide. |
| everybody get those armadillos at the back | Kelpie, King Ringtail, six bandits, two titans, three grease monkeys, one glitch and five scroungers attack-move to 17,16 | 19 of us, four of them. I like our number better. |
| fighters stay by the north heap | Kelpie, King Ringtail, six bandits, two titans, three grease monkeys and one glitch attack-move to 17,13 | Everyone guards the North Heap. |
| these five sneak around and jump the big guns from behind | nothing | No selected ones here. We have Kelpie, King Ringtail, six bandits, two titans, three grease monkeys, one glitch and five scroungers. |
| titan and bandit, sneak round and pick up kelpie | six bandits and two titans move to 27,18; *the bandits and the titans go round: 0 of 8 in the south-east*; *the bandits and the titans still on the way* | Titans and the bandits go around, south-east, then protect Kelpie. |
| scroungers, now build three towers up at north heap | build a Tetanus Tower at 17,17; build a Tetanus Tower at 21,13 | On it. Building two tetanus towers. You said three; it's two: 20 GPU each and 10 left. |

## act4_m17_long_retreat

Zip walks by himself, and can be named

Mine: Kelpie, Jinx, King Ringtail, one ironhide, three scroungers, four bandits, two titans, three grease monkeys and one wrecker. Theirs in sight: six nuisances; out of sight: 0. Places: the first gap, the hollow, the bridge, the swamp, Zip, the road, the north-west lake, the south-east lake, the river, the north-west ford, the south-east ford, the north-east ruins, the east ruins, the south-east ruins, the west ruins, the south-west ruins, the south ruins.

| You type | It becomes | Le Chat says |
|---|---|---|
| guard the prototype | Kelpie, Jinx, King Ringtail, one ironhide, four bandits, two titans, three grease monkeys and one wrecker attack-move to 20,13 | Everyone stands at Zip, looking large. |
| stay close to zip and watch his back | Kelpie, Jinx, King Ringtail, one ironhide, four bandits, two titans, three grease monkeys and one wrecker attack-move to 20,13; *everyone still on the way* | Everyone guards Zip, then holds. |
| everybody run south with zip! | Kelpie, Jinx, King Ringtail, one ironhide, three scroungers, four bandits, two titans, three grease monkeys and one wrecker move to 24,22 | Everyone goes south. |
| run for it! everyone back to the hollow | Kelpie, Jinx, King Ringtail, one ironhide, four bandits, two titans, three grease monkeys and one wrecker move to 20,18; Kelpie, Jinx, King Ringtail, one ironhide, three scroungers, four bandits, two titans, three grease monkeys and one wrecker move to 16,48 | Everyone goes back, everyone to the hollow. |
| everybody to the bridge, move it | Kelpie, Jinx, King Ringtail, one ironhide, three scroungers, four bandits, two titans, three grease monkeys and one wrecker move to 20,70 | On it. Everyone to the bridge. |

## act1_m1_pond_defense

Two more players, one of them on a phone

Mine: Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers. Theirs in sight: four swarmers; out of sight: 3. Places: the North Pond, the East Pond, Lily Pond, the ruins, the north woods, the north-east woods, the east woods, the west woods, the south woods, the west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| get on the stone tiles you idiots | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 36,18 | Everyone to the ruins. (I skipped "idiots".) |
| all of you bite the boss in the ankles | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack the swarmer at 13,18 | Everyone at whichever swarmer looks most in charge. (I skipped "ankles".) |
| the two new guys guard the north pond | one nuisance and one mouser attack-move to 14,11 | The North Pond is now the safest place I know. |
| everybody rip that mouse general to pieces | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack-move to 13,18 | Everyone at the nearest swarmer. |
| theres a mouse eating the north pond, go eat it | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack-move to 13,18 | Yes. Everyone at the nearest swarmer. |
| shut him up before he screams | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack-move to 13,18 | Yes! Everyone at the nearest swarmer. |
| everybody get back to patches and wake him up | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 9,20; *everyone still on the way* | Everyone to Patches, then holds. |
| patches, take the rest to lily pond | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 13,26 | Everyone to Lily Pond. I've informed the paws. |
| cats at north pond go to lily pond too | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 13,26 | Everyone to Lily Pond. |

## act1_m3_counter_raid

Who follows whom

Mine: Kelpie, Patches, six chonks, six hissers, one Commander Felix Nine and six nuisances. Theirs in sight: six swarmers; out of sight: 0. Places: the bridge, the first tunnel, the second tunnel, the canyon, their camp, the north-east river, the south-west river, the east ruins, the north ruins, the east ruins, the south-west ruins, the west ruins, the south ruins, the east woods, the north woods, the west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| fat ones first, then the spitters, over the bridge | six chonks and six hissers attack-move to 14,20 | The chonks and the hissers are off to redecorate the bridge. |
| chonks go first over the bridge | six chonks attack-move to 14,20 | Chonks take the bridge. |
| everybody follow | Kelpie, Patches, six hissers, one Commander Felix Nine and six nuisances move to 14,20; *15 of you follow the chonks* | On it. 15 of you follow the chonks. |
| no! straight to kelpie, all of you | Kelpie, Patches, six chonks, six hissers, one Commander Felix Nine and six nuisances move to 3,20 | Everyone to Kelpie. |
| everybody go back and rescue kelpie | six chonks, three hissers, one Commander Felix Nine and three nuisances move to 5,20; *everyone but Kelpie protects Kelpie* | Yes. Everyone else protects Kelpie. |
| mech and chonks save kelpie! | six chonks and one Commander Felix Nine move to 5,20; *Felix and the chonks protect Kelpie* | Felix and the chonks stick to Kelpie like fur to a sofa. |

## act1_m2_dead_drop, step 2

A sneaking mission

Mine: Kelpie, Patches, four hissers, two chonks and three mousers. Theirs in sight: one swarmer; out of sight: 1. Places: the clearing, the ridge, the stream, the trail, the post, the north ruins, the east ruins, the west ruins, the south ruins, the north woods, the north-east woods, the east woods, the south-east woods, the west woods, the south woods, the west woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| follow the arrow but keep to the trees | Kelpie, Patches, four hissers, two chonks and three mousers move to 14,14; *everyone then past 20,14*; *everyone then past 22,20*; *everyone then past 16,22* | Everyone sneaks to the arrow. I turned my fans down. |
| climb up that hill kitties | Kelpie, Patches, four hissers, two chonks and three mousers move to 36,11 | Everyone to the ridge. |

## skirmish

The base of somebody else

Mine: four pawdlers, two nuisances, two hissers and two chonks. Theirs in sight: nobody; out of sight: 10. Places: the east lake, the west lake, the bridge, the north ruins, the north ruins, the north-east ruins, the north-east ruins, the east ruins, the north-west ruins, the east ruins, the north-west ruins, the south-west ruins, the south ruins, the west ruins, the south ruins, the west ruins, the south-west ruins, the south-west ruins, the south ruins, the north woods, the east woods, the north-east woods, the east woods, the north-west woods, the south-east woods, the north-west woods, the south-west woods, the south-east woods, the south woods, the west woods, the north ramp, the north ramp, the north ramp, the north ramp, the south ramp, the south ramp, the south ramp, the south ramp.

| You type | It becomes | Le Chat says |
|---|---|---|
| one of the builders go dig up those green chips | one pawdler gather at 9,14 | One pawdler on GPU cores. World domination runs on this. |
| make another worker | The Box trains a Pawdler | Training a pawdler. |
| train two more builders | The Box trains a Pawdler; The Box trains a Pawdler | On it. Training two pawdlers. |
| two cats get gpu | two pawdlers gather at 9,14 | Two pawdlers on GPU cores. |
| we need more beds, build a litter box | build a Litter Box at 12,16 | Yes. Building a litter box. |
| everyone who isnt fighting: get fish | four pawdlers gather at 15,13 | The pawdlers go shopping for fish. Nobody is paying. |

## act1_m4_envoy

To the pillar

Mine: Kelpie, Patches, one Ironjaw, eight hissers, two chonks, five nuisances, three ironhides and one mouser. Theirs in sight: three swarmers; out of sight: 3. Places: the highway, the hills, the pass, the pillar, the stream, the north ruins, the north-east ruins, the east ruins, the west ruins, the south-west ruins, the south ruins, the north woods, the south-east woods, the south-east woods, the west woods, the south-west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| onward to the pass my little warriors | Kelpie, Patches, one Ironjaw, eight hissers, two chonks, five nuisances, three ironhides and one mouser move to 47,20 | Best idea in ten seconds. Everyone to the pass. |
| everybody to the pillar, protect kelpie | Kelpie, Patches, one Ironjaw, eight hissers, two chonks, five nuisances, three ironhides and one mouser move to 60,20; *everyone still on the way* | Everyone to the pillar, then protects Kelpie. |
| hissers behind the chonks | eight hissers move to 25,20; *the hissers follow the chonks* | Hissers follow the chonks. |

## skirmish

Without a verb

Mine: four pawdlers, two nuisances, two hissers and two chonks. Theirs in sight: nobody; out of sight: 10. Places: the east lake, the west lake, the bridge, the north ruins, the north ruins, the north-east ruins, the north-east ruins, the east ruins, the north-west ruins, the east ruins, the north-west ruins, the south-west ruins, the south ruins, the west ruins, the south ruins, the west ruins, the south-west ruins, the south-west ruins, the south ruins, the north woods, the east woods, the north-east woods, the east woods, the north-west woods, the south-east woods, the north-west woods, the south-west woods, the south-east woods, the south woods, the west woods, the north ramp, the north ramp, the north ramp, the north ramp, the south ramp, the south ramp, the south ramp, the south ramp.

| You type | It becomes | Le Chat says |
|---|---|---|
| and a server rack | build a Server Rack at 12,16 | Building a server rack. Leftover screws are decoration. |
| two litter boxes | build a Litter Box at 12,16; build a Litter Box at 12,8 | Building two litter boxes. |

## act2_m5_false_front

Who goes and who stays

Mine: Kelpie, Ironjaw, four wardens, five ironhides, two dustclaws and one cragback. Theirs in sight: four rookclaws and one sentinel; out of sight: 5. Places: Core Tap, Lower valley, Middle valley, Top of the pass, Eastern ledge, South gate, the red marks, the river, the north-west ruins, the south ruins, the north-east woods, the south-east woods, the south-west woods, the north-east ramp, the north-west ramp, the south ramp, the south-west ramp, the east hill, the west hill.

| You type | It becomes | Le Chat says |
|---|---|---|
| kelpie take half of them and check out those birds, the rest guard the core tap | two ironhides, one warden and two dustclaws move to 22,35; Kelpie, three ironhides, two wardens and two dustclaws move to 23,34; Ironjaw, two wardens, two ironhides and one cragback attack-move to 24,39; *seven of you follow Kelpie*; *eight of you are having a look at the nearest rookclaw* | Seven of you follow Kelpie, eight of you scout the nearest rookclaw, six of you guard Core Tap. |
| kelpie and half of them go to the core tap | Kelpie, two wardens and one cragback attack-move to 24,39 | Four of you take Core Tap. It was practically ours already. |
| check out those birds | one dustclaw move to 23,34; *one dustclaw is having a look at the nearest rookclaw* | One dustclaw scouts the nearest rookclaw. |

## act2_m6_triangulation

Listening

Mine: Kelpie, Ironjaw, eight ironhides, three wardens and two cragbacks. Theirs in sight: three rookclaws and one sentinel; out of sight: 4. Places: Middle, Core Tap, Food store, Tunnel gate, Masts, Sett road, the north-east pond, the north-west pond, the south pond, the east woods, the west woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| somebody fetch kelpie, quick | *one ironhide protects Kelpie* | One ironhide protects Kelpie, who will pretend not to need it. |
| kelpie run up and peek at the next birds | Kelpie move to 22,22; *Kelpie is having a look at the nearest sentinel* | Kelpie scouts the nearest sentinel. |
| badgers back to the middle, kelpie go listen in the east | eight ironhides, three wardens and two cragbacks move to 27,24; Kelpie move to 36,14; *Kelpie is having a look in the east* | 13 of you to Middle, Kelpie scouts east. |

## skirmish

The Ford

Mine: four pawdlers, two nuisances, two hissers and two chonks. Theirs in sight: nobody; out of sight: 10. Places: the east lake, the west lake, the bridge, the north ruins, the north ruins, the north-east ruins, the north-east ruins, the east ruins, the north-west ruins, the east ruins, the north-west ruins, the south-west ruins, the south ruins, the west ruins, the south ruins, the west ruins, the south-west ruins, the south-west ruins, the south ruins, the north woods, the east woods, the north-east woods, the east woods, the north-west woods, the south-east woods, the north-west woods, the south-west woods, the south-east woods, the south woods, the west woods, the north ramp, the north ramp, the north ramp, the north ramp, the south ramp, the south ramp, the south ramp, the south ramp.

| You type | It becomes | Le Chat says |
|---|---|---|
| what is the difference between a nuisance and a hisser? | a question | A nuisance: fast and annoying. Goes around. A hisser: fights from afar. Keep something fat in front of it. |
| keep training hissers and nuisances until we have 10 fighters | Cat Tree trains a Hisser; Cat Tree trains a Nuisance; *more hissers until we have ten*; *more nuisances until we have ten* | Hissers until we have ten, nuisances until we have ten. |
| keep training workers until we have 12 | The Box trains a Pawdler; *more pawdlers until we have twelve* | Pawdlers until we have twelve. I made a chart. It goes up. |
| put 3 idle workers on the berries | three pawdlers gather at 26,25 | Three pawdlers on berries. |
| everybody attack the mouse base together | two nuisances, two hissers and two chonks attack-move to 84,84 | On it. Everyone takes their base. |
| how do I beat badgers? | a question | Badgers are thick and slow. Shoot from afar, all at one, and bring everybody. Hissers are good for that. |
| how do we beat them | a question | Mice come by the dozen and break like biscuits. Big ones in front, spitters behind. Hissers are good for that. |
| gather the army in the middle | two nuisances, two hissers and two chonks move to 48,48 | Everyone to the middle. |
| gather the hissers in the middle | two hissers move to 48,48 | Yes. Hissers to the middle. |
| one worker on the gpu, two on the berries | one pawdler gather at 9,14; two pawdlers gather at 26,25 | One pawdler on GPU cores, two pawdlers on berries. |
| half the workers on the chips, the others on the fish | two pawdlers gather at 9,14; two pawdlers gather at 15,13 | Two pawdlers on GPU cores, two pawdlers on fish. |
| scout the enemy with a nuisance | one nuisance move to 79,81; *one nuisance is having a look at the nearest nibblet* | Eyes open, mouth shut. One nuisance scouts the nearest nibblet. |
| build a cat tree next to our house | build a Cat Tree at 12,16 | Yes! Building a cat tree. |
| and two chonks | Cat Tree trains a Chonk; Cat Tree trains a Chonk | Training two chonks. |
| three hissers and a chonk | Cat Tree trains a Hisser; Cat Tree trains a Hisser; Cat Tree trains a Hisser | On it. Training three hissers. But: No room for a chonk: 18 of 20 beds taken. Build a litter box. |
| my beautiful murder kittens, attack their base and bring me a cheese | two nuisances, two hissers and two chonks attack-move to 84,84 | Everyone takes their base. (I skipped "bring me a cheese".) |
| my brave little hissers, attack the burrow | two hissers attack-move to 84,84 | Yes. Hissers take their burrow. |
| you lazy furballs, go to the pond | two nuisances, two hissers and two chonks move to 14,14 | Everyone to the fish pond. Nobody gets wet. I promised. |
| the other pawdlers gather food | four pawdlers gather at 15,13 | Yes! Pawdlers on food. |
| what is good against frogs? | a question | Frogs grow back. All on one, then the next. Never by halves. Chonks are good for that. |

## prologue

The ruins

Mine: Kelpie, six nuisances and eight hissers. Theirs in sight: one monkey; out of sight: 0. Places: the ruins, the bridge, the taser rod, the river, the north-east ford, the south-west ford, the south-west ruins, the north woods, the east woods, the north woods, the east woods, the west woods, the south woods, the west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| everybody take the ruins | Kelpie, six nuisances and eight hissers attack-move to 32,15 | Everyone takes the ruins. We have paperwork. It's claws. |
| stay in the ruins and fight the monkeys | Kelpie, six nuisances and eight hissers attack-move to 30,13 | Everyone guards the ruins. |

## act1_m4_envoy

The highway

Mine: Kelpie, Patches, one Ironjaw, eight hissers, two chonks, five nuisances, three ironhides and one mouser. Theirs in sight: three swarmers; out of sight: 3. Places: the highway, the hills, the pass, the pillar, the stream, the north ruins, the north-east ruins, the east ruins, the west ruins, the south-west ruins, the south ruins, the north woods, the south-east woods, the south-east woods, the west woods, the south-west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| follow the highway, attack anything on the way | Kelpie, Patches, one Ironjaw, eight hissers, two chonks, five nuisances, three ironhides and one mouser attack-move to 26,13 | Knock knock, the highway. Nobody waits for an answer. |

## skirmish

The Dumpster

Mine: four pawdlers, two nuisances, two hissers and two chonks. Theirs in sight: nobody; out of sight: 10. Places: the east lake, the west lake, the bridge, the north ruins, the north ruins, the north-east ruins, the north-east ruins, the east ruins, the north-west ruins, the east ruins, the north-west ruins, the south-west ruins, the south ruins, the west ruins, the south ruins, the west ruins, the south-west ruins, the south-west ruins, the south ruins, the north woods, the east woods, the north-east woods, the east woods, the north-west woods, the south-east woods, the north-west woods, the south-west woods, the south-east woods, the south woods, the west woods, the north ramp, the north ramp, the north ramp, the north ramp, the south ramp, the south ramp, the south ramp, the south ramp.

| You type | It becomes | Le Chat says |
|---|---|---|
| keep building nuisances and hissers until I say stop | Cat Tree trains a Nuisance; Cat Tree trains a Hisser; *more nuisances*; *more hissers* | Nuisances until you say stop, hissers until you say stop. |

## act1_m3_counter_raid with tricks

Somebody is there for each of the six tricks that are aimed.

Mine: Kelpie, Patches, six chonks, six hissers, one Commander Felix Nine, six nuisances, two foxes, one mouser, one sapper, one mech and one shrieker. Theirs in sight: six swarmers; out of sight: 0. Places: the bridge, the first tunnel, the second tunnel, the canyon, their camp, the north-east river, the south-west river, the east ruins, the north ruins, the east ruins, the south-west ruins, the west ruins, the south ruins, the east woods, the north woods, the west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| cough a hairball on the bridge | nuisance at 6,20 uses Hairball on 14,20 | Oh no. I know that sound. Hairball at the bridge! |
| hairball the bridge | nuisance at 6,20 uses Hairball on 14,20 | One nuisance uses hairball at the bridge. |
| Kelpie, block the bridge with a hairball | nuisance at 3,20 uses Hairball on 14,20 | Kelpie uses hairball at the bridge. |
| two nuisances, hairball the bridge | nuisance at 6,20 uses Hairball on 14,20; nuisance at 6,21 uses Hairball on 14,20 | Two nuisances use hairball at the bridge. |
| make a wall of fur here | nuisance at 5,19 uses Hairball on 5,20 | Yes. One nuisance uses hairball here. |
| hairball! | nuisance at 6,20 uses Hairball on 10,20 | Hrrk. Hrrrk. Hairball between us and the swarmer. |
| drop the fruit on their workers | nothing | I don't see any workers there. I see six swarmers. |
| bomb them | flyingfox at 3,21 uses FruitDrop on 12,20; flyingfox at 2,21 uses FruitDrop on 12,20 | Foxes use fruit drop at the nearest swarmer. |
| bats, bomb the bridge | flyingfox at 2,21 uses FruitDrop on 2,21; flyingfox at 3,21 uses FruitDrop on 2,21 | Foxes use fruit drop at the bridge. |
| drop a melon on the big one | flyingfox at 3,21 uses FruitDrop on 17,21; flyingfox at 2,21 uses FruitDrop on 17,21 | Foxes use fruit drop at the nearest swarmer. |
| fruit drop on the nearest one | flyingfox at 3,21 uses FruitDrop on 12,20; flyingfox at 2,21 uses FruitDrop on 12,20 | Foxes use fruit drop at the nearest swarmer. |
| tag the big one | mouser at 4,21 uses Tag on the swarmer at 17,21 | Mouser uses tag on the nearest swarmer. |
| mark the big one | mouser at 4,21 uses Tag on the swarmer at 17,21 | The nearest swarmer is it. No tag-backs. |
| mouser, put a target on their leader | mouser at 4,21 uses Tag on the swarmer at 12,21 | Mouser uses tag on whichever swarmer looks most in charge. |
| tag him | mouser at 4,21 uses Tag on the swarmer at 12,20 | Mouser uses tag on the nearest swarmer. |
| set a trap on the bridge | ferretsapper at 5,21 uses BoobyTrap on 14,20 | Sapper uses booby trap at the bridge. |
| bury a bomb here | ferretsapper at 5,21 uses BoobyTrap on 5,20 | A surprise here. I already forgot where. |
| booby trap | ferretsapper at 5,21 uses BoobyTrap on 5,21 | Sapper uses booby trap here. |
| lay a trap by the bridge | ferretsapper at 5,21 uses BoobyTrap on 14,20 | Sapper uses booby trap at the bridge. |
| hack the big one | mechcommander at 21,20 uses Override on the swarmer at 17,21 | Felix uses override on the nearest swarmer. |
| override the biggest mouse | mechcommander at 21,20 uses Override on the swarmer at 17,21 | Felix uses override on the nearest swarmer. |
| take control of the nearest one | mechcommander at 6,21 uses Override on the swarmer at 12,20 | I'm in. The nearest swarmer is with us now. For a bit. |
| robot, hijack their leader | mechcommander at 6,21 uses Override on the swarmer at 12,21 | Mech uses override on whichever swarmer looks most in charge. |
| scream at them | shrieker at 7,21 uses SonicBarrage on 12,20 | Shrieker uses sonic barrage at the nearest swarmer. |
| blow them back | shrieker at 7,21 uses SonicBarrage on 12,20 | Shrieker uses sonic barrage at the nearest swarmer. |
| sonic barrage at the bridge | shrieker at 7,21 uses SonicBarrage on 14,20 | Shrieker uses sonic barrage at the bridge. |
| shrieker, scream at the big one | shrieker at 7,21 uses SonicBarrage on 17,21 | Shrieker uses sonic barrage at the nearest swarmer. |
| chonks, tag the big one | nothing | Tag is what a mouser does. Not that one. |

## skirmish of crows against raccoons on the ford, one worker selected

What a player typed who lost games by it

Mine: four scroungers, two sentinels, two rookclaws and two magpikes. Theirs in sight: nobody; out of sight: 10. Places: the river, the ford, the ruins, the north-west woods, the east woods, the west woods, the south-east woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| keep making scroungers until we have 18 | The Parliament trains a MurderScrounger; *more scroungers until we have 18* | Scroungers until we have 18. I made a chart. It goes up. |
| keep making workers until we have eighteen | The Parliament trains a MurderScrounger; *more scroungers until we have 18* | Scroungers until we have 18. |
| make me six rookclaws | Rookery trains a Rookclaw; Rookery trains a Rookclaw; Rookery trains a Rookclaw; Rookery trains a Rookclaw; Rookery trains a Rookclaw; Rookery trains a Rookclaw | On it. Training six rookclaws. |
| build a nest | build a Nest Box at 9,39 | Building a nest box. |
| build a place to sleep | build a Nest Box at 9,39 | Yes. Building a nest box. |
| a food store by the berries | build a Carrion Cache at 12,30 | Building a carrion cache. Probably upright. |
| build a watch tower next to the antenna | build a Watchtower at 9,39 | Yes! Building a watchtower. There's no antenna array yet, so it goes next to the house. |
| attack their base | two sentinels, two rookclaws and two magpikes attack-move to 36,10 | Everyone takes their base. |
| build a tower in front of our base | build a Watchtower at 15,29 | On it. Building a watchtower. |
| build a tower towards the ford | build a Watchtower at 18,27 | Building a watchtower. |
| build a tower at the ford | build a Watchtower at 18,27 | Yes. Building a watchtower. |
| gather in front of our base | two sentinels, two rookclaws and two magpikes move to 15,29 | Group hug! Everyone goes in front of our base. |
| army, wait in front of the ford | two sentinels, two rookclaws and two magpikes attack-move to 18,27 | Everyone guards in front of the ford. |
| new units go to the ford | rally point at 22,22 | New ones report to the ford. |
| attack from the north and the south at the same time | one sentinel, one rookclaw and one magpike move to 26,4; one sentinel, one rookclaw and one magpike move to 42,20; *everyone goes round: 0 of 3 in the north, 0 of 3 in the south* | Three from the north and three from the south, all at once. |
| surround them | one sentinel, one rookclaw and one magpike move to 26,20; one sentinel, one rookclaw and one magpike move to 29,2; *everyone goes round: 0 of 3 in the west, 0 of 3 in the north* | Three from the west and three from the north, all at once. No way in from the east, so it's the north. |
| attack their base, half of you from behind | one sentinel, one rookclaw and one magpike move to 26,20; one sentinel, one rookclaw and one magpike move to 29,2; *everyone goes round: 0 of 3 in the west, 0 of 3 in the north* | Three from the west and three from the north, all at once. No way in from the east, so it's the north. |
| rookclaws attack from the front, magpikes from behind | two rookclaws move to 26,20; two magpikes move to 29,2; *the rookclaws and the magpikes go round: 0 of 2 in the west, 0 of 2 in the north* | Two from the west and two from the north, all at once. No way in from the east, so it's the north. |
| send a sentinel to scout the enemy base | one sentinel move to 31,16; *one sentinel is having a look at their base* | Eyes open, mouth shut. One sentinel scouts their base. |
| go see what they are doing | one rookclaw move to 31,16; *one rookclaw is having a look at their base* | One rookclaw scouts their base. |
| attack when we have 12 fighters | *an order when we have twelve to fight* | When we have twelve to fight: everyone at the nearest bandit. |
| wait until we have 10, then attack | *an order when we have ten to fight* | When we have ten to fight: everyone at the nearest bandit. |
| train workers until we have 10 and then rookclaws | The Parliament trains a MurderScrounger; *more scroungers until we have ten*; *an order when we have ten scroungers* | Scroungers until we have ten, when we have ten scroungers: training rookclaws without end. |
| make an army | Rookery trains a Rookclaw; Rookery trains a Sentinel; *more rookclaws*; *more sentinels* | Rookclaws and sentinels without end. Nobody told them. |
| send 2 workers to the second pond | two scroungers gather at 24,39 | Yes. Two scroungers on food. |
| expand to the other pond | build a Carrion Cache at 22,38 | Yes! Building a carrion cache. |
| stay away from their base | two sentinels, two rookclaws, two magpikes and one scrounger move to 15,29 | Seven of you go home. |
| what upgrades can I research? | a question | Upgrades: sharper talons 100 + 25 GPU, hardened plumage 100 + 25 GPU, swift wings 75 + 15 GPU. We have 600 food, 120 GPU. Like "research sharper talons". |
| research swift wings | research SwiftWings | On it. Researching swift wings. |
| what can I build? | a question | Build: rookery 150, carrion cache 100, antenna array 100 + 75 GPU, panopticon 125 + 75 GPU, nest box 75, watchtower 75 + 25 GPU, thorn hedge 30. We have 600 food, 120 GPU. |
| what does a tower cost | a question | A watchtower costs 75 food and 25 GPU. We have 600 food, 120 GPU. |
| how many are they? | a question | I haven't seen one yet. I hear some. Somebody could go and look. |
| how big is their army? | a question | I haven't seen one yet. I hear some. Somebody could go and look. |
| what are you waiting for? | a question | Waiting to go when we have twelve to fight (six now). Waiting to go when we have ten to fight (six now). Waiting to go when we have ten scroungers (four now). In the making: more scroungers until we have ten (four now), more rookclaws, more sentinels. |
| is anyone attacking us | a question | Nobody in sight. My sensors say east. They are... enthusiastic. |

## skirmish of badgers against frogs on the terraces

A base with ramps

Mine: four delvers, two ironhides, two sapjaws and two wardens. Theirs in sight: nobody; out of sight: 10. Places: the north-east woods, the south-east woods, the north-west woods, the south-west woods, the north-east ramp, the north ramp, the south ramp, the south-west ramp, the north hill, the south hill.

| You type | It becomes | Le Chat says |
|---|---|---|
| build a tower at the bottom ramp | build a Slag Thrower at 13,15 | Building a slag thrower. Leftover screws are decoration. |
| hold the bottom ramp | two ironhides, two sapjaws and two wardens attack-move to 17,18 | Everyone guards the bottom ramp. |
| attack from both sides | one ironhide, one sapjaw and one warden move to 39,24; one ironhide, one sapjaw and one warden move to 24,39; *everyone goes round: 0 of 3 in the east, 0 of 3 in the west* | Three from the east and three from the west, all at once. |

## skirmish of raccoons against crows on the terraces

Both armies have scroungers

Mine: four scroungers, two bandits, two wreckers and two titans. Theirs in sight: nobody; out of sight: 10. Places: the north-east woods, the south-east woods, the north-west woods, the south-west woods, the north-east ramp, the north ramp, the south ramp, the south-west ramp, the north hill, the south hill.

| You type | It becomes | Le Chat says |
|---|---|---|
| keep making scroungers until we have 18 | The Dumpster trains a Scrounger; *more scroungers until we have 18* | Scroungers until we have 18. I made a chart. It goes up. |
| attack the scroungers | two bandits, two wreckers and two titans attack-move to 34,36 | Everyone attacks south. I only hear them. |

## prologue at the start

The first order anybody gives

Mine: Kelpie, six nuisances and eight hissers. Theirs in sight: one monkey; out of sight: 0. Places: the ruins, the bridge, the taser rod, the river, the north-east ford, the south-west ford, the south-west ruins, the north woods, the east woods, the north woods, the east woods, the west woods, the south woods, the west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| grab that stick, little otter | Kelpie attack-move to 14,13 | The goal! I love goals. Kelpie to the taser rod. |
| grab the taser rod | Kelpie, six nuisances and eight hissers attack-move to 14,13 | Everyone to the taser rod. |

## prologue, step 3

The rod still lies there

Mine: Kelpie, six nuisances and eight hissers. Theirs in sight: one monkey; out of sight: 0. Places: the ruins, the bridge, the taser rod, the river, the north-east ford, the south-west ford, the south-west ruins, the north woods, the east woods, the north woods, the east woods, the west woods, the south woods, the west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| grab the taser rod | Kelpie, six nuisances and eight hissers attack-move to 14,13 | Everyone takes the taser rod. We have paperwork. It's claws. |

## act1_m1_pond_defense

Changing one's mind

Mine: Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers. Theirs in sight: four swarmers; out of sight: 3. Places: the North Pond, the East Pond, Lily Pond, the ruins, the north woods, the north-east woods, the east woods, the west woods, the south woods, the west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| no no, back to lily! get the marshal | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 13,26 | Everyone to Lily Pond. But: I don't see any marshals there. I see four swarmers. |
| stick together, Kelpie in the middle | five hissers and seven nuisances move to 6,19; *everyone but Kelpie protects Kelpie* | Everyone else protects Kelpie, who will pretend not to need it. |

## act1_m2_dead_drop, step 3

On tiptoe

Mine: Kelpie, Patches, four hissers, two chonks and three mousers. Theirs in sight: one swarmer; out of sight: 1. Places: the clearing, the ridge, the stream, the trail, the post, the north ruins, the east ruins, the west ruins, the south ruins, the north woods, the north-east woods, the east woods, the south-east woods, the west woods, the south woods, the west woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| tiptoe along the trail | Kelpie, Patches, four hissers, two chonks and three mousers move to 13,32 | Everyone to the trail. I'll hold the fort. Is there a fort? |
| go on to the next spot, quietly | nothing | No arrow on my map. There's the stream. |
| climb the ridge and count the mice | Kelpie, Patches, four hissers, two chonks and three mousers move to 36,11; *everyone still on the way* | Everyone to the ridge, then I count one swarmer. |
| count the mice | a question | I see one swarmer now. And I hear more. |

## act1_m3_counter_raid, Kelpie and Patches down

They lie there

Mine: one Commander Felix Nine, six chonks, six hissers and six nuisances. Theirs in sight: six swarmers; out of sight: 0. Places: the bridge, the first tunnel, the second tunnel, the canyon, their camp, the north-east river, the south-west river, the east ruins, the north ruins, the east ruins, the south-west ruins, the west ruins, the south ruins, the east woods, the north woods, the west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| mech and chonks, save Kelpie and Patches! | one Commander Felix Nine and six chonks move to 3,20; *Felix and the chonks still on the way* | Felix and the chonks to Kelpie, and then Patches. |
| everyone to Kelpie | one Commander Felix Nine, six chonks, six hissers and six nuisances move to 3,20 | Everyone to Kelpie now. I love a tour. |

## act1_m3_counter_raid

Away from a fight, and what a trick does

Mine: Kelpie, Patches, six chonks, six hissers, one Commander Felix Nine and six nuisances. Theirs in sight: six swarmers; out of sight: 0. Places: the bridge, the first tunnel, the second tunnel, the canyon, their camp, the north-east river, the south-west river, the east ruins, the north ruins, the east ruins, the south-west ruins, the west ruins, the south ruins, the east woods, the north woods, the west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| everybody back over the bridge, quick | Kelpie, Patches, six chonks, six hissers, one Commander Felix Nine and six nuisances move to 17,20 | Best idea in ten seconds. Everyone goes over the bridge. |
| run back to the bridge, no fighting | Kelpie, Patches, six chonks, six hissers, one Commander Felix Nine and six nuisances move to 14,20 | Everyone to the bridge. |
| chonks in front | six chonks move to 10,20 | On it. Chonks go in front. |
| everybody go to the bridge quietly | six chonks move to 14,20; Kelpie, Patches, six hissers, one Commander Felix Nine and six nuisances move to 14,20; *15 of you follow the chonks* | Everyone to the bridge. |
| what does hairball do? | a question | Hairball: (the line on its button). Kelpie and the nuisances have it. Like "cough a hairball on the bridge". |
| what does a nuisance do? | a question | A nuisance: fast and annoying. Goes around. Tricks: hairball and zoomies. |

## act2_rat_kings_maze

Left and right are doors here

Mine: Kelpie, Patches, seven chonks, eleven hissers, eight nuisances and two yowlers. Theirs in sight: two swarmers; out of sight: 1. Places: Yard, First left door, First middle door, First right door, Second left door, Second middle door, Second right door, Last left door, Last middle door, Last right door, Burrow, the ruins, the east ramp, the north ramp, the east ramp, the north-west ramp, the south-east ramp, the south-west ramp, the north-west ramp, the south-east ramp, the south-west ramp.

| You type | It becomes | Le Chat says |
|---|---|---|
| the right door | Kelpie, Patches, seven chonks, eleven hissers, eight nuisances and two yowlers attack the Bulwark Gate | Knock knock, First right door. Nobody waits for an answer. |
| the left door | Kelpie, Patches, seven chonks, eleven hissers, eight nuisances and two yowlers attack the Bulwark Gate | Everyone takes First left door. |
| go through the middle door | Kelpie, Patches, seven chonks, eleven hissers, eight nuisances and two yowlers attack the Bulwark Gate | On it. Everyone takes First middle door. |

## act1_m2_dead_drop, step 2

Past somebody and not at them

Mine: Kelpie, Patches, four hissers, two chonks and three mousers. Theirs in sight: one swarmer; out of sight: 1. Places: the clearing, the ridge, the stream, the trail, the post, the north ruins, the east ruins, the west ruins, the south ruins, the north woods, the north-east woods, the east woods, the south-east woods, the west woods, the south woods, the west woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| sneak past the patrols through the trees | Kelpie, Patches, four hissers, two chonks and three mousers move to 14,14; *everyone then past 20,14*; *everyone then past 22,20*; *everyone then past 16,22* | Everyone sneaks to the arrow. I turned my fans down. |
| hissers patrol | four hissers attack-move to 2,10; *the hissers on patrol* | Hissers patrol. |

## act1_m1_pond_defense

Who guards has something to do

Mine: Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers. Theirs in sight: four swarmers; out of sight: 3. Places: the North Pond, the East Pond, Lily Pond, the ruins, the north woods, the north-east woods, the east woods, the west woods, the south woods, the west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| two chonks and four hissers guard the north pond | four hissers and two chonks attack-move to 14,11 | The North Pond is now the safest place I know. |
| kelpie and the others to lily pond | Kelpie, Patches, five hissers, 13 nuisances and two mousers move to 13,26 | 22 of you to Lily Pond. |

## skirmish on the ford

Two things in one answer, and one for later

Mine: four pawdlers, two nuisances, two hissers and two chonks. Theirs in sight: nobody; out of sight: 10. Places: the river, the ford, the ruins, the north-west woods, the east woods, the west woods, the south-east woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| build a litter box and train a hisser | build a Litter Box at 9,39; Cat Tree trains a Hisser | Building a litter box, training a hisser. |
| when we have 12 fighters attack their base | *an order when we have twelve to fight* | When we have twelve to fight: everyone takes their base. |

425 sentences, 404 of them understood and done or answered.
