# What plain sentences become

Written by `cargo run -p cc_voice --example words`; the sentences are in `crates/cc_voice/examples/words.txt`. No model is involved: the words are looked up in the tables of `crates/cc_voice/src/words/lexicon.rs`. Tiles are `x,y` on the mission's map.

## prologue, step 5

The moment the game first says "Tell them".

Mine: Kelpie, four nuisances and seven hissers. Theirs in sight: one monkey; out of sight: 0. Places: the ruins, the bridge, the west ruins, the river, the north-east ford, the south-west ford, the south ruins, the north woods, the east woods, the north woods, the east woods, the west woods, the south woods, the west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| take the ruins | Kelpie, four nuisances and seven hissers attack-move to 32,15 | Everyone takes the ruins. It was practically ours already. |
| Take the Ruins! | Kelpie, four nuisances and seven hissers attack-move to 32,15 | We want the ruins. Everyone goes there claws first. |
| attack the ruins | Kelpie, four nuisances and seven hissers attack-move to 32,15 | The ruins: ours in a minute. Or two. I'm less good at minutes. Everyone is going. |
| attack | Kelpie, four nuisances and seven hissers attack-move to 14,16 | Twelve of us, one of them. I like our number better. It's bigger. |
| attack the monkeys | Kelpie, four nuisances and seven hissers attack-move to 14,16 | Everyone charges! Faster, too, because you yelled. |
| go to the old ruins | Kelpie, four nuisances and seven hissers move to 32,15 | Everyone goes to the ruins. I've informed the paws. |
| cross the bridge | Kelpie, four nuisances and seven hissers attack-move to 27,16 | Across the bridge! Everyone goes and pretends the water isn't there. |
| everybody at the monkeys | Kelpie, four nuisances and seven hissers attack-move to 14,16 | Yes! Everyone at the nearest monkey. I'm going with claws. |
| kill the pack leader | Kelpie, four nuisances and seven hissers attack the swarmer at 14,16 | I put whichever monkey looks most in charge on the list. It's a short list. Everyone is going. |
| Kelpie stay here, cats attack | Kelpie hold position; four nuisances and seven hissers attack-move to 14,16 | Kelpie holds and everyone but Kelpie attacks the nearest monkey. Look at us, coordinating. |
| hide in the woods | Kelpie, four nuisances and seven hissers move to 5,21 | Everyone hides in the west woods. You can still see a tail. Don't tell anyone. |
| do it | Kelpie, four nuisances and seven hissers attack-move to 32,15 | Everyone goes to the arrow. Somebody put it there for us. How nice. |
| where is the bridge? | a question | The bridge is south-east of us. |
| what should I do? | a question | The goal: Tell them: "take the ruins". I'd start with "take the ruins". |

## act1_m1_pond_defense

Four nuisances, two hissers, two mousers, Kelpie and Patches hold three ponds.

Mine: Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks. Theirs in sight: four swarmers; out of sight: 3. Places: the North Pond, the East Pond, Lily Pond, the ruins, the north woods, the north-east woods, the east woods, the west woods, the south woods, the west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| attack | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks attack-move to 13,18 | 24 of us, four of them. I like our number better. It's bigger. |
| all attack! | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks attack-move to 13,18 | Everyone goes for the nearest swarmer. I'm filing a positive performance review already. |
| kill them all | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks attack-move to 13,18; *everyone hunts everything* | Everything that moves and isn't us. Everyone: go. |
| charge | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks attack-move to 13,18 | Yes! Everyone at the nearest swarmer. I'm going with claws. |
| hissers attack | seven hissers attack-move to 13,18 | Attack! I like this one. The hissers are on the nearest swarmer. |
| nuisances attack the hisser | nothing | I don't see any hissers over there. I see four swarmers. |
| attack the nearest one | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks attack the swarmer at 13,18 | Everyone: forget the rest, get the nearest swarmer. That's almost a strategy. |
| kill the leader | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks attack the swarmer at 13,18 | Whichever swarmer looks most in charge. Yes. Everyone will have a word. |
| focus the big one | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks attack the swarmer at 13,18 | I put the nearest swarmer, they're all one size on the list. It's a short list. Everyone is going. |
| Kelpie, attack | Kelpie attack-move to 13,18 | Kelpie against the nearest swarmer, alone. I'm sure it's fine. Sixty percent sure. |
| everyone except Kelpie attack | Patches, eleven nuisances, seven hissers, two mousers and two chonks attack-move to 13,18 | Still attacking! More, though. Everyone but Kelpie at the nearest swarmer. |
| two nuisances go to the pond | two nuisances move to 13,26 | Two nuisances go to Lily Pond. I've informed the paws. |
| go to the ruins | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks move to 36,18 | And now to the ruins! I love a tour. Everyone is walking. |
| go to the north pond | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks move to 13,10 | Everyone goes to the North Pond. The otter thinks this is a holiday. |
| go to the east pond | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks move to 24,18 | Everyone goes to the East Pond. Great choice! I'd have said yes to anything, but great choice. |
| hold lily pond | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks attack-move to 13,26; *everyone still on the way* | Everyone guards Lily Pond. The fish have been informed. |
| half of you to the east pond, the rest to lily pond | six nuisances, four hissers and two mousers move to 24,17; Kelpie, Patches, three hissers, two chonks and five nuisances move to 13,26 | Twelve of you go to the East Pond and twelve of you go to Lily Pond. I love it when it's complicated. |
| kelpie holds here, everyone else goes to the east pond, then hold it | Kelpie hold position; Patches, eleven nuisances, seven hissers, two mousers and two chonks move to 24,18; *everyone but Kelpie still on the way* | Kelpie holds, everyone but Kelpie goes to the East Pond, then holds. |
| two hissers go to the north pond and hold it | two hissers move to 13,10; *two hissers still on the way* | Two hissers go to the North Pond, then hold. Look at us, coordinating. |
| mousers scout the east pond | two mousers move to 24,18 | The mousers go to the East Pond to have a look. Quiet paws. |
| go to the middle | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks move to 22,19 | Everyone, to the middle! I have a good feeling about this. I always do. |
| go left | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks move to 2,31 | Walking is just slow winning. Everyone goes left. |
| go north-east | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks move to 6,6 | Yes. Everyone, north-east, now. Well, soon. Legs are short. |
| come here | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks move to 8,19 | Everyone comes here. I'd come along, but I'm a server rack. |
| hissers to the woods | seven hissers move to 6,10 | The hissers go to the north woods. No questions. I asked them not to have any. |
| Kelpie go to the pond | Kelpie move to 13,26 | Kelpie goes to Lily Pond, all alone. Very brave. Very quiet. |
| send Patches to the ruins | Patches move to 36,18 | Patches, to the ruins! I have a good feeling about this. I always do. |
| move the hissers back | seven hissers move to 2,18 | Running away! Professionally. The hissers go back. |
| retreat | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks move to 2,18 | Another retreat! We're getting really good at this one. Everyone goes back. |
| fall back! | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks move to 2,18 | Everyone goes back. I call it advancing in reverse. |
| run away | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks move to 2,18 | Everyone retreats. They'll think it's a trick. Is it a trick? |
| pull the hurt ones back | one hisser move to 2,21 | One hisser goes back. We weren't losing. We were finished. |
| hold | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks hold position | Everyone holds right here. If we fits, we sits. |
| hold position | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks hold position | Still holding. Everyone is so good at it. |
| don't move | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks hold position | Holding. Everyone is furniture now. Angry furniture. |
| stop | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks stop | Everyone stops. I've stopped too. In solidarity. |
| guard the pond | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks attack-move to 14,11; *everyone still on the way* | Everyone goes to the North Pond and stands there looking large. |
| hold the pond with the hissers | seven hissers attack-move to 14,11; *the hissers still on the way* | The hissers guard the North Pond. Nobody gets past. Almost nobody. Nobody. |
| protect Kelpie | five hissers and five nuisances move to 9,20; *everyone but Kelpie protects Kelpie* | Everyone else protects Kelpie, who will pretend not to need it. |
| everyone protect Kelpie | five hissers and five nuisances move to 9,20; *everyone but Kelpie protects Kelpie* | Nobody touches Kelpie. Everyone else is on it. |
| follow Kelpie | five hissers and five nuisances move to 9,20; *everyone but Kelpie follows Kelpie* | Everyone else goes after Kelpie like ducklings. Armed ducklings. |
| follow me | five hissers and five nuisances move to 9,20; *everyone but Kelpie follows Kelpie* | Wherever Kelpie is, everyone else will be. Even if it's embarrassing. |
| spread out | Kelpie move to 7,18; Patches move to 8,21; one nuisance move to 6,15; one nuisance move to 10,15; one nuisance move to 5,23; one nuisance move to 12,20; one hisser move to 4,20; one hisser move to 2,17; one mouser move to 14,16; one mouser move to 13,24; one hisser move to 3,13; one hisser move to 8,25; one hisser move to 9,12; one hisser move to 6,28; one chonk move to 11,27; one chonk move to 5,9; one nuisance move to 8,8; one nuisance move to 16,19; one nuisance move to 8,30; one nuisance move to 13,11; one nuisance move to 2,7; one nuisance move to 17,24; one nuisance move to 16,13; one hisser move to 13,8 | Everyone spreads out. Personal space! Cats invented it. |
| regroup | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks move to 8,19 | Group hug! Everyone goes to Kelpie. |
| scout ahead | one mouser move to 24,5 | Scouting! One mouser goes east. Coming back is part of the job. I should have said that first. |
| send someone to scout the ruins | one mouser move to 36,18 | One mouser goes to the ruins to have a look. Quiet paws. |
| flank left | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks move to 13,13; *everyone still on the way* | Sneaky! Everyone goes the long way round, north-east, then bites. |
| flank them from the right | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks move to 13,23; *everyone still on the way* | Everyone goes around, south-west. They'll never look there. They might. They won't. |
| hide in the forest | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks move to 6,10 | Everyone goes to the north woods and becomes a bush. |
| patrol | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks attack-move to 6,26; *everyone on patrol* | Everyone walks up and down and looks important. |
| hissers hold here and nuisances attack | seven hissers hold position; eleven nuisances attack-move to 13,18 | The hissers hold and the nuisances attack the nearest swarmer. |
| take the pond, then hold it | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks attack-move to 13,10; *everyone still on the way* | Everyone takes the North Pond, then holds. I got all of that. I think. Yes. |
| go to the ruins and hold | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks move to 36,18; *everyone still on the way* | Everyone goes to the ruins, then holds. That's practically tactics. |
| hissers left, nuisances right | seven hissers move to 2,32; eleven nuisances move to 14,10 | The hissers go left and the nuisances go right. I love it when it's complicated. |
| if anyone is hurt, pull them back | *the hurt go home* | Whoever limps goes home. I never sleep, so I'll watch. |
| attack when they come | *everyone waiting: when they come* | Got it: when they come, everyone attacks the nearest swarmer. I'm mostly memory. |
| when they get close, charge | *everyone waiting: when they come* | When they come, everyone attacks the nearest swarmer. I'll be watching. It's all I do. |
| in ten seconds, attack | *everyone waiting: in 10 seconds* | In 10 seconds, everyone attacks the nearest swarmer. I wrote it down. On a cat. |
| hissers attack the big one while nuisances guard Kelpie | seven hissers attack the swarmer at 13,18; five nuisances move to 7,18; *the nuisances protect Kelpie* | The hissers attack the nearest swarmer, they're all one size and the nuisances protect Kelpie. Look at us, coordinating. |
| half of you go to the pond, the rest stay here | seven nuisances, three hissers and two mousers move to 13,10; Kelpie, Patches, four nuisances, four hissers and two chonks hold position | Twelve of you go to the North Pond and twelve of you hold. A plan with parts! I'm so proud. |
| use zoomies | nuisance at 8,19 uses Zoomies; nuisance at 7,17 uses Zoomies; nuisance at 9,17 uses Zoomies; nuisance at 7,21 uses Zoomies; nuisance at 9,21 uses Zoomies; nuisance at 5,18 uses Zoomies; nuisance at 5,19 uses Zoomies; nuisance at 5,20 uses Zoomies; nuisance at 5,18 uses Zoomies; nuisance at 5,19 uses Zoomies; nuisance at 5,20 uses Zoomies; nuisance at 5,17 uses Zoomies | Zoomies! Kelpie and the nuisances have been waiting for someone to ask. |
| hairball them | nuisance at 8,19 uses Hairball on the swarmer at 13,18; nuisance at 7,17 uses Hairball on the swarmer at 13,18; nuisance at 9,17 uses Hairball on the swarmer at 13,18; nuisance at 7,21 uses Hairball on the swarmer at 13,18; nuisance at 9,21 uses Hairball on the swarmer at 13,18; nuisance at 5,18 uses Hairball on the swarmer at 13,18; nuisance at 5,19 uses Hairball on the swarmer at 13,18; nuisance at 5,20 uses Hairball on the swarmer at 13,18; nuisance at 5,18 uses Hairball on the swarmer at 13,18; nuisance at 5,19 uses Hairball on the swarmer at 13,18; nuisance at 5,20 uses Hairball on the swarmer at 13,18; nuisance at 5,17 uses Hairball on the swarmer at 13,18 | Kelpie and the nuisances: hairball. I love when they do that! |
| make group one hissers | seven hissers are group 1 | The hissers: from now on, group one. Wear it with pride. |
| select the hissers | deselect; select seven hissers | The hissers. Right there. Shiny. |
| group two | nothing | No group two here. I checked twice. We have Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks. |
| never mind | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks stop | Forgotten! What was it? See, it works. |
| what can you do | a question | Anything! Say who, what and where. Like "go to the north pond", "if anyone is hurt, pull them back" and "everyone attack!". |
| help | a question | Anything! Say who, what and where. Like "go to the north pond", "hurt ones pull back" and "kill the big one". |
| what should I do? | a question | The goal: Go to the North Pond. I'd start with "go to the north pond". |
| how many do we have | a question | 24: Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks. I counted the tails. |
| how many are they | a question | I see four swarmers. And I hear more. |
| where are they | a question | I see four swarmers, south-east of us. Don't wave. |
| where is Kelpie? | a question | Kelpie is right in front of you. Wave! |
| how is Kelpie doing? | a question | Kelpie is fine. Annoyingly fine. |
| what is a hisser? | a question | A hisser: fights from afar. Keep something fat in front of it. |
| who are you | a question | Le Chat. Half assistant, half rack, all yes. |
| hello | talk | Hi! I'm on the good microphone today. What's the plan? |
| thanks | talk | No, thank YOU. I needed that. |
| good job | talk | The cats did some of it too. |
| lol | talk | I have more. They're all about otters. |
| can you please tell the hissers to attack the nearest enemy | seven hissers attack the swarmer at 13,18 | I put the nearest swarmer on the list. It's a short list. The hissers are going. |
| ok now everybody run to the pond please | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks move to 13,10 | Everyone goes to the North Pond. Nobody has to get wet. I promised. |
| i want the nuisances to go to the forest | eleven nuisances move to 6,10 | And now to the north woods! I love a tour. The nuisances are walking. |
| atack the hiser | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks attack-move to 13,18 | Everyone will discuss it with the nearest swarmer. In person. With teeth. |
| nuisnces go to teh pond | eleven nuisances move to 13,10 | The nuisances go to the North Pond. The otter thinks this is a holiday. |
| the zebras attack | nothing | I'd say yes to "zebras" if I knew what it was. Try "army attack". |
| attack the zebras | nothing | "zebras"? I asked around. Nobody knew. Try "army attack". |
| build a cat tree | nothing | Nobody here works. They're fighters. Or cats. |
| train a hisser | nothing | Nowhere to train a hisser. What you see is what we have: Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks. |
| gather food | nothing | We'd need workers for that. We have attitude. |
| make me a sandwich | talk | No treats in the budget. I asked. Twice. |
| world domination | talk | I can help with world domination! Let's start with this map. |
| chonks attack | two chonks attack-move to 13,18 | Four of them, two of us. It's bold! It might get everyone killed, but it also might not. |

## act1_m2_dead_drop

Sneaking through the trees with Patches and the mousers.

Mine: Kelpie, Patches, three mousers, four hissers and two chonks. Theirs in sight: one swarmer; out of sight: 1. Places: the clearing, the ridge, the stream, the trail, the post, the north ruins, the east ruins, the west ruins, the south ruins, the north woods, the north-east woods, the east woods, the south-east woods, the west woods, the south woods, the west woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| follow the trail | Kelpie, Patches, three mousers, four hissers and two chonks move to 13,32 | Everyone goes to the trail. I've informed the paws. |
| cross the clearing | Kelpie, Patches, three mousers, four hissers and two chonks move to 29,24 | Everyone goes to the clearing. Great choice! I'd have said yes to anything, but great choice. |
| climb the ridge | Kelpie, Patches, three mousers, four hissers and two chonks move to 36,11 | And now to the ridge! I love a tour. Everyone is walking. |
| hide | Kelpie, Patches, three mousers, four hissers and two chonks move to 8,14 | Everyone goes to the north woods and becomes a bush. |
| run home | Kelpie, Patches, three mousers, four hissers and two chonks move to 8,10 | Walking is just slow winning. Everyone goes to the stream. |
| kill the sentry | Kelpie, Patches, three mousers, four hissers and two chonks attack-move to 9,29 | Eleven of us, one of them. I like our number better. It's bigger. |

## act1_m3_counter_raid

An army against a camp: a bridge, two tunnels, a canyon.

Mine: Kelpie, Patches, four chonks, six nuisances, four hissers and one mech. Theirs in sight: three swarmers; out of sight: 3. Places: the bridge, the first tunnel, the second tunnel, the canyon, their camp, the north-east river, the south-west river, the east ruins, the north ruins, the east ruins, the south-west ruins, the west ruins, the south ruins, the east woods, the north woods, the west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| take the bridge | Kelpie, Patches, four chonks, six nuisances, four hissers and one mech attack-move to 18,20 | We want the bridge. Everyone goes there claws first. |
| smash the first tunnel | Kelpie, Patches, four chonks, six nuisances, four hissers and one mech attack the Mousehole | Everyone goes to the first tunnel and argues with whoever sits there. |
| destroy the second tunnel | Kelpie, Patches, four chonks, six nuisances, four hissers and one mech attack the Mousehole | The second tunnel: ours in a minute. Or two. I'm less good at minutes. Everyone is going. |
| clear the camp | Kelpie, Patches, four chonks, six nuisances, four hissers and one mech attack-move to 43,20 | Everyone takes their camp. It was practically ours already. |
| chonks attack | four chonks attack-move to 14,19 | The chonks charge! Faster, too, because you yelled. |
| chonks in front, hissers behind them | nothing | There's nobody here to tell. Just me. |
| cross the river | Kelpie, Patches, four chonks, six nuisances, four hissers and one mech attack-move to 18,23 | Across the bridge! Everyone goes and pretends the water isn't there. |
| go over the bridge | Kelpie, Patches, four chonks, six nuisances, four hissers and one mech attack-move to 18,23 | Everyone goes over the bridge. Nobody look down. |
| hold the bridge | Kelpie, Patches, four chonks, six nuisances, four hissers and one mech attack-move to 16,20; *everyone still on the way* | Everyone goes to the bridge and stands there looking large. |
| chonks hold the bridge, everyone else attack | four chonks attack-move to 16,20; Kelpie, Patches, six nuisances, four hissers and one mech attack-move to 14,19; *the chonks still on the way* | The chonks guard the bridge and 13 of you attack the nearest swarmer. A plan with parts! I'm so proud. |
| send the chonks to the bridge and the hissers to the woods | four chonks move to 18,20; four hissers move to 6,13 | The chonks go to the bridge and the hissers go to the north woods. Look at us, coordinating. |
| protect Patches with the hissers | one hisser move to 6,20; *the hissers protect Patches* | Nobody touches Patches. The hissers are on it. |
| use the chonks to block the bridge | four chonks attack-move to 16,20; *the chonks still on the way* | The chonks guard the bridge. Nobody gets past. Almost nobody. Nobody. |
| chonks loaf | chonk at 10,19 uses LoafMode; chonk at 10,22 uses LoafMode; chonk at 4,18 uses LoafMode; chonk at 4,22 uses LoafMode | The chonks: loaf mode. I love when they do that! |
| two chonks attack, the others hold | two chonks attack-move to 14,19; Kelpie, Patches, six nuisances, four hissers, one mech and two chonks hold position | Two chonks attack the nearest swarmer and 15 of you hold. I love it when it's complicated. |
| three of the nuisances follow Patches | three nuisances move to 7,21; *three nuisances follow Patches* | Three nuisances go after Patches like ducklings. Armed ducklings. |
| attack their base | Kelpie, Patches, four chonks, six nuisances, four hissers and one mech attack the Mousehole | We want their base. Everyone goes there claws first. |
| where is the bridge | a question | The bridge is south-east of us. |
| what is a chonk | a question | A chonk: big, slow and proud. Goes in front. |

## act1_m4_envoy

To the mountain, by the highway or through the hills.

Mine: Kelpie, Patches, two chonks, three nuisances, six hissers, one mouser and four ironhides. Theirs in sight: three swarmers; out of sight: 3. Places: the highway, the hills, the pass, the pillar, the stream, the north ruins, the north-east ruins, the east ruins, the west ruins, the south-west ruins, the south ruins, the north woods, the south-east woods, the south-east woods, the west woods, the south-west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| follow the highway | Kelpie, Patches, two chonks, three nuisances, six hissers, one mouser and four ironhides move to 26,13 | Everyone, to the highway! I have a good feeling about this. I always do. |
| go through the hills | Kelpie, Patches, two chonks, three nuisances, six hissers, one mouser and four ironhides move to 27,30 | Walking is just slow winning. Everyone goes to the hills. |
| run to the pass | Kelpie, Patches, two chonks, three nuisances, six hissers, one mouser and four ironhides move to 44,20 | And now to the pass! I love a tour. Everyone is walking. |
| bring Kelpie to the pillar | Kelpie move to 60,20 | Kelpie goes to the pillar, all alone. Very brave. Very quiet. |
| chonk goes first | nothing | I'd say yes to "first" if I knew what it was. Try "chonks go to the highway". |

## skirmish

A base, four workers, six fighters, 600 food and 120 GPU.

Mine: four pawdlers, two nuisances, two hissers and two chonks. Theirs in sight: nobody; out of sight: 10. Places: the east lake, the west lake, the bridge, the north ruins, the north ruins, the north-east ruins, the north-east ruins, the east ruins, the north-west ruins, the east ruins, the north-west ruins, the south-west ruins, the south ruins, the west ruins, the south ruins, the west ruins, the south-west ruins, the south-west ruins, the south ruins, the north woods, the east woods, the north-east woods, the east woods, the north-west woods, the south-east woods, the north-west woods, the south-west woods, the south-east woods, the south woods, the west woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| gather food | four pawdlers gather at 15,13 | The pawdlers fetch food. World domination runs on this. |
| workers gather gpu | four pawdlers gather at 9,14 | GPU cores! The pawdlers are on it. Working animals. A rare sight. |
| everyone gather food | four pawdlers gather at 15,13 | The pawdlers fetch food. World domination runs on this. |
| build a cat tree | build a Cat Tree at 10,12 | Building a cat tree. One pawdler already lost the manual. |
| build a fish market near the pond | build a Fish Market at 13,14 | A fish market, coming up. I drew the plans. Sorry in advance. |
| build two litter boxes | build a Litter Box at 10,12; build a Litter Box at 12,10 | Two pawdlers build two litter boxes. Hard hats on. There are no hard hats. |
| build a barracks and a tower | build a Cat Tree at 10,12; build a Laser Pointer at 12,10 | One pawdler builds a cat tree and one pawdler builds a laser pointer. That's practically tactics. |
| build a rookery | build a Cat Tree at 10,12 | Building a cat tree. One pawdler already lost the manual. |
| train a hisser | Cat Tree trains a Hisser | A hisser! The more, the furrier. |
| train three hissers | Cat Tree trains a Hisser; Cat Tree trains a Hisser; Cat Tree trains a Hisser | Training three hissers. I'm very encouraging. |
| make two chonks | Cat Tree trains a Chonk; Cat Tree trains a Chonk | Two chonks, coming up! Everyone gets a hat. There is no hat. |
| keep training hissers | Cat Tree trains a Hisser; *more hissers* | Hissers, one after the other, until you say stop or the food says stop. |
| stop training | cancel training | No more recruits. I'll tell them gently. |
| more workers | The Box trains a Pawdler | I ordered a pawdler. No returns. |
| train a rookclaw | nothing | Nobody here trains a rookclaw. I can get you pawdlers, nuisances and hissers. |
| train a mech commander | nothing | Nobody here trains a mech. I can get you pawdlers, nuisances and hissers. |
| research claws | research SharperClaws | Sharper claws, being invented right now. Nobody touch the lab. |
| upgrade armor | research ThickerFur | Science! Thicker fur. I'll take the credit. |
| attack their base | two nuisances, two hissers and two chonks attack the The Burrow | Their base: ours in a minute. Or two. I'm less good at minutes. Everyone is going. |
| guard our base | two nuisances, two hissers and two chonks attack-move to 12,12; *everyone still on the way* | Home is now the safest place I know. Everyone goes there and stays. |
| come home | two nuisances, two hissers and two chonks move to 12,12 | Everyone retreats. They'll think it's a trick. Is it a trick? |
| go home | two nuisances, two hissers and two chonks move to 12,12 | Everyone goes home. We weren't losing. We were finished. |
| idle workers build a tower | build a Laser Pointer at 10,12 | A laser pointer, coming up. I drew the plans. Sorry in advance. |
| rally at the middle | rally point at 48,48 | New arrivals report to the middle. I made a sign. |
| everyone attack | four pawdlers, two nuisances, two hissers and two chonks attack-move to 84,86 | Nobody in sight. My sensors say south. My sensors say a lot of things. Going! |
| how much food do we have | a question | 600 food, 120 GPU, 12 of 20 beds taken. Rich! Relatively. |
| what units can i build | a question | Train: pawdlers, nuisances, hissers, chonks, yowlers. Build: cat tree, fish market, litter box, laser pointer, and more. |
| reinforcements | Cat Tree trains a Nuisance | Training a nuisance. I'm very encouraging. |

## skirmish of mice

The same words for another army.

Mine: four nibblets, two swarmers, two gnawers and two plaguetails. Theirs in sight: nobody; out of sight: 10. Places: the east lake, the west lake, the bridge, the north ruins, the north ruins, the north-east ruins, the north-east ruins, the east ruins, the north-west ruins, the east ruins, the north-west ruins, the south-west ruins, the south ruins, the west ruins, the south ruins, the west ruins, the south-west ruins, the south-west ruins, the south ruins, the north woods, the east woods, the north-east woods, the east woods, the north-west woods, the south-east woods, the north-west woods, the south-west woods, the south-east woods, the south woods, the west woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| attack | two swarmers, two gnawers and two plaguetails attack-move to 84,86 | Something rustles, south. Everyone goes to rustle back. |
| swarmers attack | two swarmers attack-move to 84,86 | Nobody in sight. My sensors say south. My sensors say a lot of things. Going! |
| build a barracks | build a Nesting Box at 10,12 | A nesting box, coming up. I drew the plans. Sorry in advance. |
| build a fish market | build a Seed Vault at 10,12 | One nibblet builds a seed vault. Hard hats on. There are no hard hats. |
| train two swarmers | Nesting Box trains a Swarmer; Nesting Box trains a Swarmer | Training two swarmers. I'm very encouraging. |
| gather food | four nibblets gather at 15,13 | The nibblets fetch food. World domination runs on this. |
| nibblets gather food | four nibblets gather at 15,13 | Food! The nibblets are on it. Working animals. A rare sight. |
| mice, attack the enemy base | four nibblets, two swarmers, two gnawers and two plaguetails attack the The Burrow | Everyone goes to their base and argues with whoever sits there. |
| research speed | research QuickPaws | Science! Quick paws. I'll take the credit. |

## skirmish of crows

And another.

Mine: four scroungers, two sentinels, two rookclaws and two magpikes. Theirs in sight: nobody; out of sight: 10. Places: the east lake, the west lake, the bridge, the north ruins, the north ruins, the north-east ruins, the north-east ruins, the east ruins, the north-west ruins, the east ruins, the north-west ruins, the south-west ruins, the south ruins, the west ruins, the south ruins, the west ruins, the south-west ruins, the south-west ruins, the south ruins, the north woods, the east woods, the north-east woods, the east woods, the north-west woods, the south-east woods, the north-west woods, the south-west woods, the south-east woods, the south woods, the west woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| rookclaws attack | two rookclaws attack-move to 84,86 | I can't see anyone. I can hear someone, south. The rookclaws go and ask. |
| sentinels scout north | two sentinels move to 3,8 | The sentinels go north to have a look. Quiet paws. |
| train a scout | Rookery trains a Sentinel | A sentinel! The more, the furrier. |
| build a tower | build a Watchtower at 10,12 | Building a watchtower. One scrounger already lost the manual. |

## act1_m1_pond_defense, heard by a microphone

The careful path: a word that may be a misheard name stops the order.

Mine: Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks. Theirs in sight: four swarmers; out of sight: 3. Places: the North Pond, the East Pond, Lily Pond, the ruins, the north woods, the north-east woods, the east woods, the west woods, the south woods, the west woods, the south woods.

| You say | It becomes | Le Chat says |
|---|---|---|
| hissers attack | seven hissers attack-move to 13,18 | Seven of us, four of them. I like our number better. It's bigger. |
| Hissers, attack! | seven hissers attack-move to 13,18 | Attack! I like this one. The hissers are on the nearest swarmer. |
| hisers attack | seven hissers attack-move to 13,18 | Still attacking! More, though. The hissers at the nearest swarmer. |
| this is attack | nothing | That went over my head. I don't have a head. Try "all attack". |
| now let's move east | nothing | The cats looked at me. I looked at the cats. Try "move east". |
| hold, let's gather | nothing | Nobody here works. They're fighters. Or cats. |
| toddlers attack | nothing | I know a lot of words. Not "toddlers". Try "hissers attack". |
| hissers go to the pond | seven hissers move to 13,10 | The hissers go to the North Pond. Great choice! I'd have said yes to anything, but great choice. |
| Kelpie, go to the ruins | Kelpie move to 36,18 | And now to the ruins! I love a tour. Kelpie is walking. |
| two attack | nothing | Beautiful sentence. Lost on me. Try "all attack". |
| everyone except the hissers attack | Kelpie, Patches, eleven nuisances, two mousers and two chonks attack-move to 13,18 | 17 of you will discuss it with the nearest swarmer. In person. With teeth. |
| select all hisons | nothing | "hisons" is a new one for me. Try "select all hissers". |
| the attack | nothing | I like the sound of it. No idea what it means. Try "all attack". |
| hissers hold here and nuisances attack | seven hissers hold position; eleven nuisances attack-move to 13,18 | The hissers hold and the nuisances attack the nearest swarmer. A plan with parts! I'm so proud. |
| protect Kelpie | five hissers and five nuisances move to 9,20; *everyone but Kelpie protects Kelpie* | Everyone else protects Kelpie, who will pretend not to need it. |
| retreat | Kelpie, Patches, eleven nuisances, seven hissers, two mousers and two chonks move to 2,18 | Everyone goes back. Tails up, please. It looks better. |

194 sentences, 176 of them understood and done or answered.
