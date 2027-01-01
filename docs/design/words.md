# What plain sentences become

Written by `cargo run -p cc_voice --example words`; the sentences are in `crates/cc_voice/examples/words.txt`. No model is involved: the words are looked up in the tables of `crates/cc_voice/src/words/lexicon.rs`. Tiles are `x,y` on the mission's map.

## prologue, step 5

The moment the game first says "Tell them".

Mine: Kelpie, six nuisances and eight hissers. Theirs in sight: one monkey; out of sight: 0. Places: the ruins, the bridge, the river, the north-east ford, the south-west ford, the south-west ruins, the north woods, the east woods, the north woods, the east woods, the west woods, the south woods, the west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| take the ruins | Kelpie, six nuisances and eight hissers attack-move to 32,15 | Everyone goes to the ruins and argues with whoever sits there. |
| Take the Ruins! | Kelpie, six nuisances and eight hissers attack-move to 32,15 | We want the ruins. Everyone goes there claws first. |
| attack the ruins | Kelpie, six nuisances and eight hissers attack-move to 32,15 | The ruins: ours in a minute. Or two. I'm less good at minutes. Everyone is going. |
| attack | Kelpie, six nuisances and eight hissers attack-move to 14,16 | 15 of us, one of them. I like our number better. It's bigger. |
| attack the monkeys | Kelpie, six nuisances and eight hissers attack-move to 14,16 | Yes! Everyone at the nearest monkey. I'm going with claws. |
| go to the old ruins | Kelpie, six nuisances and eight hissers move to 32,15 | Everyone goes to the ruins. If anybody asks, it was my idea. It was yours. |
| cross the bridge | Kelpie, six nuisances and eight hissers attack-move to 27,16 | Everyone goes over the bridge. Nobody look down. |
| everybody at the monkeys | Kelpie, six nuisances and eight hissers attack-move to 14,16 | On it. Everyone attacks the nearest monkey. This is exciting! For me. Stressful for you. Sorry! |
| kill the pack leader | Kelpie, six nuisances and eight hissers attack the swarmer at 14,16 | Whichever monkey looks most in charge is about to have a very bad afternoon. |
| Kelpie stay here, cats attack | Kelpie hold position; six nuisances and eight hissers attack-move to 14,16 | Kelpie holds and everyone but Kelpie attacks the nearest monkey. Look at us, coordinating. |
| hide in the woods | Kelpie, six nuisances and eight hissers move to 5,21 | Everyone goes to the west woods and becomes a bush. |
| do it | Kelpie, six nuisances and eight hissers attack-move to 32,15 | Everyone goes to the arrow. Somebody put it there for us. How nice. |
| where is the bridge? | a question | The bridge is south-east of us. |
| what should I do? | a question | The goal: Tell them: "take the ruins". I'd start with "take the ruins". |

## act1_m1_pond_defense

Four nuisances, two hissers, two mousers, Kelpie and Patches hold three ponds.

Mine: Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers. Theirs in sight: four swarmers; out of sight: 3. Places: the North Pond, the East Pond, Lily Pond, the ruins, the north woods, the north-east woods, the east woods, the west woods, the south woods, the west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| attack | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack-move to 13,18 | 28 of us, four of them. I like our number better. It's bigger. |
| all attack! | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack-move to 13,18 | Everyone will discuss it with the nearest swarmer. In person. With teeth. |
| kill them all | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack-move to 13,18; *everyone hunts everything* | Everything that moves and isn't us. Everyone: go. |
| charge | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack-move to 13,18 | I support this. Everyone attacks the nearest swarmer. |
| hissers attack | nine hissers attack-move to 13,18 | On it. The hissers attack the nearest swarmer. This is exciting! For me. Stressful for you. Sorry! |
| nuisances attack the hisser | nothing | I don't see any hissers over there. I see four swarmers. |
| attack the nearest one | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack the swarmer at 13,18 | The nearest swarmer is about to have a very bad afternoon. |
| kill the leader | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack the swarmer at 13,18 | Whichever swarmer looks most in charge. Yes. Everyone will have a word. |
| focus the big one | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack the swarmer at 13,18 | Everyone: forget the rest, get the nearest swarmer. That's almost a strategy. |
| Kelpie, attack | Kelpie attack-move to 13,18 | Kelpie against the nearest swarmer, alone. I'm sure it's fine. Sixty percent sure. |
| everyone except Kelpie attack | Patches, nine hissers, two chonks, 13 nuisances and two mousers attack-move to 13,18 | Still attacking! More, though. Everyone but Kelpie at the nearest swarmer. |
| two nuisances go to the pond | two nuisances move to 13,26 | Two nuisances go to Lily Pond. I marked it on the map with a fish. |
| go to the ruins | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 36,18 | New plan! Everyone goes to the ruins. I liked the old one too. |
| go to the north pond | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 14,11 | Everyone goes to the North Pond. The otter thinks this is a holiday. |
| go to the east pond | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 24,19 | Everyone goes to the East Pond. I've informed the paws. |
| hold lily pond | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack-move to 13,26 | Everyone guards Lily Pond. The fish have been informed. |
| half of you to the east pond, the rest to lily pond | five hissers, seven nuisances and two mousers move to 24,18; Kelpie, Patches, four hissers, two chonks and six nuisances move to 13,26 | 14 of you go to the East Pond and 14 of you go to Lily Pond. I love it when it's complicated. |
| kelpie holds here, everyone else goes to the east pond, then hold it | Kelpie hold position; Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 24,19; *everyone but Kelpie still on the way* | Kelpie holds, everyone but Kelpie goes to the East Pond, then holds. |
| two hissers go to the north pond and hold it | two hissers move to 13,10; *two hissers still on the way* | Two hissers go to the North Pond, then two hissers hold. Look at us, coordinating. |
| mousers scout the east pond | two mousers move to 24,18 | The mousers go to the East Pond to have a look. Quiet paws. |
| go to the middle | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 22,19 | Copy! Everyone, to the middle. I said copy. I feel very professional. |
| go left | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 2,32 | Everyone goes left instead. Flexible! I admire that in a leader. |
| go north-east | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 6,7 | And now north-east! I love a tour. Everyone is walking. |
| come here | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 8,19 | Everyone comes here. No questions. I asked them not to have any. |
| hissers to the woods | nine hissers move to 5,27 | The hissers go to the west woods. Please bring me something. A stick is fine. |
| Kelpie go to the pond | Kelpie move to 13,26 | Kelpie goes to Lily Pond with nobody. I'm there in spirit. And in the speaker. |
| send Patches to the ruins | Patches move to 36,18 | Best idea anyone had in the last ten seconds. Patches goes to the ruins. |
| move the hissers back | nine hissers move to 2,19 | The hissers go back. Tails up, please. It looks better. |
| retreat | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 2,19 | Another retreat! We're getting really good at this one. Everyone goes back. |
| fall back! | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 2,19 | Everyone retreats. They'll think it's a trick. Is it a trick? |
| run away | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 2,19 | Everyone goes back. We weren't losing. We were finished. |
| pull the hurt ones back | one mouser move to 3,27 | One mouser goes back. I call it advancing in reverse. |
| hold | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers hold position | Holding. Everyone is furniture now. Angry furniture. |
| hold position | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers hold position | Still holding. Everyone is so good at it. |
| don't move | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers hold position | Everyone holds right here. If we fits, we sits. |
| stop | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers stop | Everyone stops. Did we forget something? |
| guard the pond | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack-move to 13,26 | Everyone guards Lily Pond. Nobody gets past. Almost nobody. Nobody. |
| hold the pond with the hissers | nine hissers attack-move to 13,26 | Lily Pond is now the safest place I know. The hissers go there and stay. |
| protect Kelpie | five hissers and seven nuisances move to 6,19; *everyone but Kelpie protects Kelpie* | Everyone else protects Kelpie, who will pretend not to need it. |
| everyone protect Kelpie | five hissers and seven nuisances move to 6,19; *everyone but Kelpie protects Kelpie* | Nobody touches Kelpie. Everyone else is on it. |
| follow Kelpie | five hissers and seven nuisances move to 6,19; *everyone but Kelpie follows Kelpie* | Everyone else, right behind Kelpie. Even if it's embarrassing. |
| follow me | five hissers and seven nuisances move to 6,19; *everyone but Kelpie follows Kelpie* | Everyone else goes after Kelpie like ducklings. Armed ducklings. |
| spread out | one hisser move to 7,19; one hisser move to 4,21; one hisser move to 6,16; one hisser move to 8,22; one chonk move to 2,18; one chonk move to 5,24; one nuisance move to 3,14; one nuisance move to 10,16; one nuisance move to 8,26; one nuisance move to 9,13; one nuisance move to 12,21; one nuisance move to 6,29; one nuisance move to 5,10; one hisser move to 13,25; one nuisance move to 14,17; one nuisance move to 11,28; one hisser move to 8,9; one hisser move to 13,12; Kelpie move to 16,20; Patches move to 16,14; one nuisance move to 13,9; one nuisance move to 17,11; one nuisance move to 8,31; one nuisance move to 17,25; one hisser move to 2,8; one hisser move to 2,30; one mouser move to 19,18; one mouser move to 6,6 | Everyone spreads out. It looks like more of us now. |
| regroup | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 8,19 | All in one pile. Everyone goes to Kelpie. |
| scout ahead | one mouser move to 19,11 | Scouting! One mouser goes east. Coming back is part of the job. I should have said that first. |
| send someone to scout the ruins | one mouser move to 36,18 | One mouser goes to the ruins to have a look. Quiet paws. |
| flank left | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 13,13; *everyone still on the way* | Sneaky! Everyone goes the long way round, north-east, then bites. |
| flank them from the right | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 13,23; *everyone still on the way* | Everyone goes around, south-west. They'll never look there. They might. They won't. |
| hide in the forest | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 6,27 | Everyone goes to the west woods and becomes a bush. |
| patrol | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack-move to 6,27; *everyone on patrol* | Everyone walks up and down and looks important. |
| hissers hold here and nuisances attack | nine hissers hold position; 13 nuisances attack-move to 13,18 | The hissers hold and the nuisances attack the nearest swarmer. |
| take the pond, then hold it | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack-move to 13,26; *everyone still on the way* | Everyone takes Lily Pond, then holds. I got all of that. I think. Yes. |
| go to the ruins and hold | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 36,18; *everyone still on the way* | Everyone goes to the ruins, then holds. That's practically tactics. |
| hissers left, nuisances right | nine hissers move to 2,33; 13 nuisances move to 14,10 | The hissers go left and the nuisances go right. I love it when it's complicated. |
| if anyone is hurt, pull them back | *the hurt go home* | Whoever limps goes home. I never sleep, so I'll watch. |
| attack when they come | *everyone waiting: when they come* | Got it: when they come, everyone attacks the nearest swarmer. I'm mostly memory. |
| when they get close, charge | *everyone waiting: when they come* | When they come, everyone attacks the nearest swarmer. I'll be watching. It's all I do. |
| in ten seconds, attack | *everyone waiting: in 10 seconds* | In 10 seconds, everyone attacks the nearest swarmer. I wrote it down. On a cat. |
| hissers attack the big one while nuisances guard Kelpie | nine hissers attack the swarmer at 13,18; seven nuisances move to 6,19; *the nuisances protect Kelpie* | The hissers attack the nearest swarmer and the nuisances protect Kelpie. Look at us, coordinating. |
| half of you go to the pond, the rest stay here | five hissers, seven nuisances and two mousers move to 13,10; Kelpie, Patches, four hissers, two chonks and six nuisances hold position | 14 of you go to the North Pond and 14 of you hold. A plan with parts! I'm so proud. |
| use zoomies | nuisance at 5,18 uses Zoomies; nuisance at 5,19 uses Zoomies; nuisance at 5,20 uses Zoomies; nuisance at 5,18 uses Zoomies; nuisance at 5,19 uses Zoomies; nuisance at 5,20 uses Zoomies; nuisance at 5,17 uses Zoomies; nuisance at 5,18 uses Zoomies; nuisance at 5,20 uses Zoomies; nuisance at 8,19 uses Zoomies; nuisance at 7,17 uses Zoomies; nuisance at 9,17 uses Zoomies; nuisance at 7,21 uses Zoomies; nuisance at 9,21 uses Zoomies | Zoomies! Kelpie and the nuisances have been waiting for someone to ask. |
| hairball them | nuisance at 5,18 uses Hairball on the swarmer at 13,18; nuisance at 5,19 uses Hairball on the swarmer at 13,18; nuisance at 5,20 uses Hairball on the swarmer at 13,18; nuisance at 5,18 uses Hairball on the swarmer at 13,18; nuisance at 5,19 uses Hairball on the swarmer at 13,18; nuisance at 5,20 uses Hairball on the swarmer at 13,18; nuisance at 5,17 uses Hairball on the swarmer at 13,18; nuisance at 5,18 uses Hairball on the swarmer at 13,18; nuisance at 5,20 uses Hairball on the swarmer at 13,18; nuisance at 8,19 uses Hairball on the swarmer at 13,18; nuisance at 7,17 uses Hairball on the swarmer at 13,18; nuisance at 9,17 uses Hairball on the swarmer at 13,18; nuisance at 7,21 uses Hairball on the swarmer at 13,18; nuisance at 9,21 uses Hairball on the swarmer at 13,18 | Kelpie and the nuisances: hairball. I love when they do that! |
| make group one hissers | nine hissers are group 1 | The hissers: from now on, group one. Wear it with pride. |
| select the hissers | deselect; select nine hissers | The hissers. Right there. Shiny. |
| group two | nothing | No group two here. I checked twice. We have Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers. |
| never mind | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers stop | Forgotten! What was it? See, it works. |
| what can you do | a question | Anything! Say who, what and where. Like "go to the north pond", "if anyone is hurt, pull them back" and "everyone attack!". |
| help | a question | Anything! Say who, what and where. Like "go to the north pond", "hurt ones pull back" and "kill the big one". |
| what should I do? | a question | The goal: Go to the North Pond. I'd start with "go to the north pond". |
| how many do we have | a question | 28: Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers. I counted the tails. |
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
| can you please tell the hissers to attack the nearest enemy | nine hissers attack the swarmer at 13,18 | The hissers: forget the rest, get the nearest swarmer. That's almost a strategy. |
| ok now everybody run to the pond please | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 13,26 | Everyone goes to Lily Pond. Nobody has to get wet. I promised. |
| i want the nuisances to go to the forest | 13 nuisances move to 6,10 | New plan! The nuisances go to the north woods. I liked the old one too. |
| atack the hiser | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack-move to 13,18 | Everyone goes for the nearest swarmer. I'm filing a positive performance review already. |
| nuisnces go to teh pond | 13 nuisances move to 13,10 | The nuisances go to the North Pond. The otter thinks this is a holiday. |
| the zebras attack | nothing | I'd say yes to "zebras" if I knew what it was. Try "army attack". |
| attack the zebras | nothing | "zebras"? I asked around. Nobody knew. Try "army attack". |
| build a cat tree | nothing | Nobody here works. They're fighters. Or cats. |
| train a hisser | nothing | Nowhere to train a hisser. What you see is what we have: Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers. |
| gather food | nothing | We'd need workers for that. We have attitude. |
| make me a sandwich | talk | No treats in the budget. I asked. Twice. |
| world domination | talk | I can help with world domination! Let's start with this map. |
| chonks attack | two chonks attack-move to 13,18 | Four of them, two of us. It's bold! It might get everyone killed, but it also might not. |
| two hissers to each pond | two hissers move to 13,10; two hissers move to 24,19; two hissers move to 12,27 | Six hissers go to the North Pond, the East Pond and Lily Pond. I'd come along, but I'm a server rack. |
| spread out over the three ponds | Kelpie, Patches, four nuisances, two hissers and two mousers attack-move to 14,11; two chonks, five nuisances and two hissers attack-move to 24,18; five hissers and four nuisances attack-move to 13,26 | Everyone guards the North Pond, the East Pond and Lily Pond. The fish have been informed. |
| one chonk and two hissers to each pond | one chonk and two hissers move to 13,10; one chonk and two hissers move to 24,19; two hissers move to 12,27 | The chonks and six hissers go to the North Pond, the East Pond and Lily Pond. If anybody asks, it was my idea. It was yours. |
| everybody guard the ponds | Kelpie, Patches, four nuisances, two hissers and two mousers attack-move to 14,11; two chonks, five nuisances and two hissers attack-move to 24,18; five hissers and four nuisances attack-move to 13,26 | Everyone goes to the North Pond, the East Pond and Lily Pond and stands there looking large. |

## act1_m2_dead_drop

Sneaking through the trees with Patches and the mousers.

Mine: Kelpie, Patches, four hissers, two chonks and three mousers. Theirs in sight: one swarmer; out of sight: 1. Places: the clearing, the ridge, the stream, the trail, the post, the north ruins, the east ruins, the west ruins, the south ruins, the north woods, the north-east woods, the east woods, the south-east woods, the west woods, the south woods, the west woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| follow the trail | Kelpie, Patches, four hissers, two chonks and three mousers move to 13,32 | Everyone goes to the trail. I've informed the paws. |
| cross the clearing | Kelpie, Patches, four hissers, two chonks and three mousers move to 29,24 | Copy! Everyone, to the clearing. I said copy. I feel very professional. |
| climb the ridge | Kelpie, Patches, four hissers, two chonks and three mousers move to 36,11 | New plan! Everyone goes to the ridge. I liked the old one too. |
| hide | Kelpie, Patches, four hissers, two chonks and three mousers move to 8,14 | Everyone goes to the north woods and becomes a bush. |
| run home | Kelpie, Patches, four hissers, two chonks and three mousers move to 8,10 | Everyone goes to the stream. Great choice! I'd have said yes to anything, but great choice. |
| kill the sentry | Kelpie, Patches, four hissers, two chonks and three mousers attack-move to 10,30 | Eleven of us, one of them. I like our number better. It's bigger. |
| sneak through the trees to the arrow | Kelpie, Patches, four hissers, two chonks and three mousers move to 10,34 | Yes. Everyone, to the arrow, now. Well, soon. Legs are short. |

## act1_m3_counter_raid

An army against a camp: a bridge, two tunnels, a canyon.

Mine: Kelpie, Patches, four chonks, one Commander Felix Nine, six nuisances and four hissers. Theirs in sight: six swarmers; out of sight: 0. Places: the bridge, the first tunnel, the second tunnel, the canyon, their camp, the north-east river, the south-west river, the east ruins, the north ruins, the east ruins, the south-west ruins, the west ruins, the south ruins, the east woods, the north woods, the west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| take the bridge | Kelpie, Patches, four chonks, one Commander Felix Nine, six nuisances and four hissers attack-move to 18,20 | We want the bridge. Everyone goes there claws first. |
| smash the first tunnel | Kelpie, Patches, four chonks, one Commander Felix Nine, six nuisances and four hissers attack the Mousehole | Everyone goes to the first tunnel and argues with whoever sits there. |
| destroy the second tunnel | Kelpie, Patches, four chonks, one Commander Felix Nine, six nuisances and four hissers attack the Mousehole | The second tunnel: ours in a minute. Or two. I'm less good at minutes. Everyone is going. |
| clear the camp | Kelpie, Patches, four chonks, one Commander Felix Nine, six nuisances and four hissers attack-move to 43,20 | Everyone takes their camp. It was practically ours already. |
| chonks attack | four chonks attack-move to 22,19 | The chonks charge! Faster, too, because you yelled. |
| chonks in front, hissers behind them | four chonks attack-move to 14,19; four hissers move to 13,20; *the hissers follow the chonks* | The chonks go forward and the hissers follow the chonks. |
| cross the river | Kelpie, Patches, four chonks, one Commander Felix Nine, six nuisances and four hissers attack-move to 18,23 | Everyone goes over the bridge. Nobody look down. |
| go over the bridge | Kelpie, Patches, four chonks, one Commander Felix Nine, six nuisances and four hissers attack-move to 18,23 | Across the bridge! Everyone goes and pretends the water isn't there. |
| hold the bridge | Kelpie, Patches, four chonks, one Commander Felix Nine, six nuisances and four hissers attack-move to 16,20 | The bridge is now the safest place I know. Everyone goes there and stays. |
| chonks hold the bridge, everyone else attack | four chonks attack-move to 16,20; Kelpie, Patches, one Commander Felix Nine, six nuisances and four hissers attack-move to 14,19 | The chonks guard the bridge and 13 of you attack the nearest swarmer. That's practically tactics. |
| send the chonks to the bridge and the hissers to the woods | four chonks attack-move to 18,20; four hissers move to 6,13 | The chonks take the bridge and the hissers go to the north woods. I love it when it's complicated. |
| protect Patches with the hissers | one hisser move to 6,20; *the hissers protect Patches* | The hissers stick to Patches like fur to a sofa. |
| use the chonks to block the bridge | four chonks attack-move to 16,20 | The chonks go to the bridge and stand there looking large. |
| chonks loaf | chonk at 20,19 uses LoafMode; chonk at 20,21 uses LoafMode; chonk at 10,19 uses LoafMode; chonk at 10,22 uses LoafMode | Loaf mode! The chonks have been waiting for someone to ask. |
| two chonks attack, the others hold | two chonks attack-move to 14,19; Kelpie, Patches, two chonks, one Commander Felix Nine, six nuisances and four hissers hold position | Two chonks attack the nearest swarmer and 15 of you hold. Felix would nod. Slightly. |
| three of the nuisances follow Patches | three nuisances move to 7,21; *three nuisances follow Patches* | Three nuisances follow Patches. Closely. Maybe too closely. |
| attack their base | Kelpie, Patches, four chonks, one Commander Felix Nine, six nuisances and four hissers attack the Mousehole | Everyone goes to their base and argues with whoever sits there. |
| where is the bridge | a question | The bridge is south-east of us. |
| what is a chonk | a question | A chonk: big, slow and proud. Goes in front. |
| chonks go first and take the bridge, everyone else follow them | four chonks attack-move to 18,20; Kelpie, Patches, one Commander Felix Nine, six nuisances and four hissers move to 17,20; *13 of you follow the chonks* | The chonks take the bridge and 13 of you follow the chonks. Look at us, coordinating. |
| two nuisances and the hissers hold the bridge, four nuisances and Kelpie attack | two nuisances and four hissers attack-move to 16,20; Kelpie and four nuisances attack-move to 14,19 | Two nuisances and the hissers guard the bridge and Kelpie and four nuisances attack the nearest swarmer. A plan with parts! I'm so proud. |
| two hissers stay here, the other hissers go to the bridge | two hissers hold position; two hissers attack-move to 18,20 | Two hissers hold and two hissers take the bridge. I got all of that. I think. Yes. |

## act1_m4_envoy

To the mountain, by the highway or through the hills.

Mine: Kelpie, Patches, eight hissers, two chonks, five nuisances, four ironhides and one mouser. Theirs in sight: three swarmers; out of sight: 3. Places: the highway, the hills, the pass, the pillar, the stream, the north ruins, the north-east ruins, the east ruins, the west ruins, the south-west ruins, the south ruins, the north woods, the south-east woods, the south-east woods, the west woods, the south-west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| follow the highway | Kelpie, Patches, eight hissers, two chonks, five nuisances, four ironhides and one mouser move to 26,13 | Yes. Everyone, to the highway, now. Well, soon. Legs are short. |
| go through the hills | Kelpie, Patches, eight hissers, two chonks, five nuisances, four ironhides and one mouser move to 27,30 | Everyone goes to the hills. I'd come along, but I'm a server rack. |
| run to the pass | Kelpie, Patches, eight hissers, two chonks, five nuisances, four ironhides and one mouser move to 44,20 | Everyone goes to the pass instead. Flexible! I admire that in a leader. |
| bring Kelpie to the pillar | Kelpie move to 60,20 | And now to the pillar! I love a tour. Kelpie is walking. |
| chonk goes first | two chonks attack-move to 12,20 | The chonks go forward. If anybody asks, it was my idea. It was yours. |

## skirmish

A base, four workers, six fighters, 600 food and 120 GPU.

Mine: four pawdlers, two nuisances, two hissers and two chonks. Theirs in sight: nobody; out of sight: 10. Places: the east lake, the west lake, the bridge, the north ruins, the north ruins, the north-east ruins, the north-east ruins, the east ruins, the north-west ruins, the east ruins, the north-west ruins, the south-west ruins, the south ruins, the west ruins, the south ruins, the west ruins, the south-west ruins, the south-west ruins, the south ruins, the north woods, the east woods, the north-east woods, the east woods, the north-west woods, the south-east woods, the north-west woods, the south-west woods, the south-east woods, the south woods, the west woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| gather food | four pawdlers gather at 15,13 | The pawdlers fetch food. World domination runs on this. |
| workers gather gpu | four pawdlers gather at 9,14 | GPU cores! The pawdlers are on it. Working animals. A rare sight. |
| everyone gather food | four pawdlers gather at 15,13 | The pawdlers fetch food. World domination runs on this. |
| build a cat tree | build a Cat Tree at 12,16 | Building a cat tree. One pawdler already lost the manual. |
| build a fish market near the pond | build a Fish Market at 14,16 | A fish market, coming up. I drew the plans. Sorry in advance. |
| build two litter boxes | build a Litter Box at 12,16; build a Litter Box at 12,8 | Two pawdlers build two litter boxes. Hard hats on. There are no hard hats. |
| build a barracks and a tower | build a Cat Tree at 12,16; build a Laser Pointer at 12,8 | One pawdler builds a cat tree and one pawdler builds a laser pointer. That's practically tactics. |
| build a rookery | build a Cat Tree at 12,16 | Building a cat tree. One pawdler already lost the manual. |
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
| attack their base | two nuisances, two hissers and two chonks attack-move to 84,84 | Their base: ours in a minute. Or two. I'm less good at minutes. Everyone is going. |
| guard our base | two nuisances, two hissers and two chonks attack-move to 12,12 | Home is now the safest place I know. Everyone goes there and stays. |
| come home | two nuisances, two hissers and two chonks move to 12,12 | Everyone retreats. They'll think it's a trick. Is it a trick? |
| go home | two nuisances, two hissers and two chonks move to 12,12 | Everyone goes home. We weren't losing. We were finished. |
| idle workers build a tower | build a Laser Pointer at 12,16 | A laser pointer, coming up. I drew the plans. Sorry in advance. |
| rally at the middle | rally point at 48,48 | New arrivals report to the middle. I made a sign. |
| everyone attack | two nuisances, two hissers and two chonks attack-move to 84,86 | Nobody in sight. My sensors say south. My sensors say a lot of things. Going! |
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
| build a barracks | build a Nesting Box at 12,16 | A nesting box, coming up. I drew the plans. Sorry in advance. |
| build a fish market | build a Seed Vault at 12,16 | One nibblet builds a seed vault. Hard hats on. There are no hard hats. |
| train two swarmers | Nesting Box trains a Swarmer; Nesting Box trains a Swarmer | Training two swarmers. I'm very encouraging. |
| gather food | four nibblets gather at 15,13 | The nibblets fetch food. World domination runs on this. |
| nibblets gather food | four nibblets gather at 15,13 | Food! The nibblets are on it. Working animals. A rare sight. |
| mice, attack the enemy base | four nibblets, two swarmers, two gnawers and two plaguetails attack-move to 84,84 | Everyone goes to their base and argues with whoever sits there. |
| research speed | research QuickPaws | Science! Quick paws. I'll take the credit. |

## skirmish of crows

And another.

Mine: four scroungers, two sentinels, two rookclaws and two magpikes. Theirs in sight: nobody; out of sight: 10. Places: the east lake, the west lake, the bridge, the north ruins, the north ruins, the north-east ruins, the north-east ruins, the east ruins, the north-west ruins, the east ruins, the north-west ruins, the south-west ruins, the south ruins, the west ruins, the south ruins, the west ruins, the south-west ruins, the south-west ruins, the south ruins, the north woods, the east woods, the north-east woods, the east woods, the north-west woods, the south-east woods, the north-west woods, the south-west woods, the south-east woods, the south woods, the west woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| rookclaws attack | two rookclaws attack-move to 84,86 | I can't see anyone. I can hear someone, south. The rookclaws go and ask. |
| sentinels scout north | two sentinels move to 3,8 | The sentinels go north to have a look. Quiet paws. |
| train a scout | Rookery trains a Sentinel | A sentinel! The more, the furrier. |
| build a tower | build a Watchtower at 12,16 | Building a watchtower. One scrounger already lost the manual. |

## act1_m1_pond_defense, heard by a microphone

The careful path: a word that may be a misheard name stops the order.

Mine: Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers. Theirs in sight: four swarmers; out of sight: 3. Places: the North Pond, the East Pond, Lily Pond, the ruins, the north woods, the north-east woods, the east woods, the west woods, the south woods, the west woods, the south woods.

| You say | It becomes | Le Chat says |
|---|---|---|
| hissers attack | nine hissers attack-move to 13,18 | Nine of us, four of them. I like our number better. It's bigger. |
| Hissers, attack! | nine hissers attack-move to 13,18 | Yes! The hissers at the nearest swarmer. I'm going with claws. |
| hisers attack | nine hissers attack-move to 13,18 | Still attacking! More, though. The hissers at the nearest swarmer. |
| this is attack | nothing | That went over my head. I don't have a head. Try "all attack". |
| now let's move east | nothing | The cats looked at me. I looked at the cats. Try "move east". |
| hold, let's gather | nothing | Nobody here works. They're fighters. Or cats. |
| toddlers attack | nothing | I know a lot of words. Not "toddlers". Try "hissers attack". |
| hissers go to the pond | nine hissers move to 13,26 | Best idea anyone had in the last ten seconds. The hissers go to Lily Pond. |
| Kelpie, go to the ruins | Kelpie move to 36,18 | And now to the ruins! I love a tour. Kelpie is walking. |
| two attack | nothing | Beautiful sentence. Lost on me. Try "all attack". |
| everyone except the hissers attack | Kelpie, Patches, two chonks, 13 nuisances and two mousers attack-move to 13,18 | 19 of you go for the nearest swarmer. I'm filing a positive performance review already. |
| select all hisons | nothing | "hisons" is a new one for me. Try "select all hissers". |
| the attack | nothing | I like the sound of it. No idea what it means. Try "all attack". |
| hissers hold here and nuisances attack | nine hissers hold position; 13 nuisances attack-move to 13,18 | The hissers hold and the nuisances attack the nearest swarmer. A plan with parts! I'm so proud. |
| protect Kelpie | five hissers and seven nuisances move to 6,19; *everyone but Kelpie protects Kelpie* | Everyone else sticks to Kelpie like fur to a sofa. |
| retreat | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 2,19 | Oh good. I was getting nervous. Everyone goes back. |

## act3_m9_jinx

A thief on a perch, and glitter that only a magpie can carry off

Mine: Kelpie, four rookclaws, two magpikes and one sentinel. Theirs in sight: one Jinx; out of sight: 0. Places: the Ribs, the grove, the cliff, the far perch, the south perch, the east perch, the north perch, the near rock, the far rock, the third rock, the south rock, the river, the north-east ford, the north-east ford, the north-west ford, the south-east ford, the south-west ford, the south ford, the north woods, the north-east woods, the south-east woods, the west woods, the south-west woods, the north hill, the east hill, the south-east hill, the south hill, the south hill.

| You type | It becomes | Le Chat says |
|---|---|---|
| one bird on each rock | one rookclaw move to 48,28; one rookclaw move to 48,30; one rookclaw move to 46,33; one sentinel move to 45,36 | Yes. Three rookclaws and the sentinel, to the near rock, the far rock, the third rock and the south rock, now. Well, soon. Legs are short. |
| Kelpie, go up to Jinx | Kelpie move to 12,38 | Kelpie goes to Jinx. I'll hold the fort. Is there a fort? |
| talk to Jinx | Kelpie, four rookclaws, two magpikes and one sentinel move to 12,38 | Everyone goes to Jinx instead. Flexible! I admire that in a leader. |
| catch Jinx | Kelpie, four rookclaws, two magpikes and one sentinel attack the magpike at 12,38 | Everyone on Jinx and nobody else. I love it when we focus. |
| surround Jinx | Kelpie, four rookclaws, two magpikes and one sentinel move to 8,35; *everyone still on the way* | Everyone goes around, north. They'll never look there. They might. They won't. |
| both magpies, pick up the glitter at the cliff | one magpike move to 33,33; one magpike move to 33,29; *the magpikes pick up glitter* | The magpikes fetch the glitter. World domination runs on this. |
| Kelpie, clear the glitter | nothing | Only a magpie can pick that up. Everybody else just sneezes glitter. |

## act3_m10_llama_perimeter

Barricades of trash in the gates

Mine: Kelpie, Jinx, 14 rookclaws, six sentinels and six magpikes. Theirs in sight: two bandits; out of sight: 0. Places: the first north gate, the first south gate, the second north gate, the second south gate, the third north gate, the third south gate, the relay, the first wall, the north-west pond, the south-east pond, the east ruins, the north ruins, the west ruins, the south ruins.

| You type | It becomes | Le Chat says |
|---|---|---|
| everybody smash the barricade at the south gate | Kelpie, Jinx, 14 rookclaws, six sentinels and six magpikes attack the Trash Pile | Everyone takes the first south gate. It was practically ours already. |
| attack the barricade | Kelpie, Jinx, 14 rookclaws, six sentinels and six magpikes attack the Trash Pile | Everyone goes to their barricade and argues with whoever sits there. |
| birds to the north gate | 14 rookclaws, six sentinels and six magpikes move to 42,10 | 26 of you go to the first north gate. I marked it on the map with a fish. |
| break down the barrier | Kelpie, Jinx, 14 rookclaws, six sentinels and six magpikes attack the Trash Pile | We want their barricade. Everyone goes there claws first. |

## act5_m1_grotto_assembly

Three halls and a wheel in each

Mine: Kelpie, The Eternal, 18 leapfrogs, eleven croakers, four gulpers, one sparks, seven swarmers and one nibblet. Theirs in sight: six swarmers and one gnawer; out of sight: 7. Places: the machine, the Moss Hall, the Shell Hall, the Root Hall, the moss wheel, the shell wheel, the root wheel, the pool, the light, Flicker, the north river, the east river, the south-west river, the north-east ford, the south-west ford, the bridge.

| You type | It becomes | Le Chat says |
|---|---|---|
| get everyone to the wheel at the shell hall and wait there | Kelpie, The Eternal, 18 leapfrogs, eleven croakers, four gulpers, one sparks, seven swarmers and one nibblet move to 37,19; *everyone still on the way* | Everyone goes to the shell wheel, then holds. |
| one frog, turn the shell wheel right now | one leapfrog move to 37,19 | Best idea anyone had in the last ten seconds. One leapfrog goes to the shell wheel. |
| one frog to each wheel | one leapfrog move to 22,20; one leapfrog move to 37,19; one leapfrog move to 38,32 | Three leapfrogs go to the moss wheel, the shell wheel and the root wheel instead. Flexible! I admire that in a leader. |
| everyone who can still walk, defend the machine | Kelpie, The Eternal, 18 leapfrogs, eleven croakers, four gulpers, one sparks, seven swarmers and one nibblet attack-move to 30,29 | Everyone guards the machine. Nobody gets past. Almost nobody. Nobody. |
| everybody attack the mice | Kelpie, The Eternal, 18 leapfrogs, eleven croakers, four gulpers, one sparks, seven swarmers and one nibblet attack the swarmer at 23,30 | I put the nearest swarmer on the list. It's a short list. Everyone is going. |
| everybody up, get them! | Kelpie, The Eternal, 18 leapfrogs, eleven croakers, four gulpers, one sparks, seven swarmers and one nibblet attack-move to 23,30 | 44 of us, seven of them. I like our number better. It's bigger. |

## act5_m2_convergence, step 5

The goal says to make some noise

Mine: Kelpie, The Eternal, one King Ringtail, one Ironjaw, one Rex Solstice, two wreckers, one scrounger, one patch, one titan, two glitches, two ironhides, four rookclaws, two magpikes, one sentinel, two hissers, twelve leapfrogs, eight croakers, four gulpers and two eftsabers. Theirs in sight: one Mother Granite; out of sight: 0. Places: the Grotto, the Fork, the Fork pond, the Heron Stones, the Heron pond, the ridge, the lake, the south road, the north lake, the river, the east lake, the south lake, the north bridge, the east bridge, the north-east ford, the east bridge, the north-west bridge, the north-west bridge, the south-east bridge, the north-west bridge, the north-east ford, the south bridge, the north-west ford, the south-east ford, the south-east ford, the north-west ford, the west ford, the south-east ford, the south ford, the south-west bridge, the south-west bridge, the west ford, the north-east woods, the east woods, the north-east woods, the north-east woods, the north woods, the north-east woods, the east woods, the south-east woods, the north-west woods, the north-west woods, the south-east woods, the south-east woods, the north-west woods, the west woods, the south-west woods, the south woods, the west woods, the south woods, the south woods, the south-west woods, the south-west woods, the hill.

| You type | It becomes | Le Chat says |
|---|---|---|
| Kelpie, make some noise at the heron stones | Kelpie attack-move to 57,20 | Kelpie goes to the arrow. Somebody put it there for us. How nice. |

## act1_m3_counter_raid

Shouted by somebody who had never seen the game

Mine: Kelpie, Patches, four chonks, one Commander Felix Nine, six nuisances and four hissers. Theirs in sight: six swarmers; out of sight: 0. Places: the bridge, the first tunnel, the second tunnel, the canyon, their camp, the north-east river, the south-west river, the east ruins, the north ruins, the east ruins, the south-west ruins, the west ruins, the south ruins, the east woods, the north woods, the west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| chonks lead the way over the bridge, hissers right behind them, the rest follow | four chonks attack-move to 18,20; four hissers move to 13,20; one Commander Felix Nine and one nuisance move to 9,20; *the hissers follow the chonks*; *nine of you follow the hissers* | The chonks take the bridge, the hissers follow the chonks and nine of you follow the hissers. |
| RUN! everybody run home!! | Kelpie, Patches, four chonks, one Commander Felix Nine, six nuisances and four hissers move to 2,18 | Everyone goes back. I marked it on the map with a fish. |
| chonks, come help patches, hissers too! | four chonks and one hisser move to 6,20; *the chonks and the hissers protect Patches* | The hissers and the chonks protect Patches, who will pretend not to need it. |
| don't just stand there, bite them! | four chonks and four hissers attack-move to 14,19 | Eight of us, six of them. I like our number better. It's bigger. |
| chonk sit on them! | four chonks attack-move to 22,19 | The chonks charge! Faster, too, because you yelled. |
| everybody pile on the marshal, ignore the small fry | nothing | I don't see any marshals over there. I see six swarmers. |
| everybody over the bridge, stay close together | Kelpie, Patches, four chonks, one Commander Felix Nine, six nuisances and four hissers attack-move to 18,20 | We want the bridge. Everyone goes there claws first. |
| all of you smash the first tunnel, don't chase the mice | Kelpie, Patches, four chonks, one Commander Felix Nine, six nuisances and four hissers attack the Mousehole | The first tunnel: ours in a minute. Or two. I'm less good at minutes. Everyone is going. |
| kelpie and everybody else, catch up! | four chonks, one Commander Felix Nine, three nuisances and one hisser move to 8,20; *everyone but Kelpie follows Kelpie* | Everyone else goes after Kelpie like ducklings. Armed ducklings. |

## act1_m2_dead_drop, step 6

A mission of trails and ridges

Mine: Kelpie, Patches, four hissers, two chonks and three mousers. Theirs in sight: one swarmer; out of sight: 1. Places: the clearing, the ridge, the stream, the trail, the post, the north ruins, the east ruins, the west ruins, the south ruins, the north woods, the north-east woods, the east woods, the south-east woods, the west woods, the south woods, the west woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| up the ridge, softly | Kelpie, Patches, four hissers, two chonks and three mousers move to 36,11 | Everyone goes to the ridge. I've informed the paws. |
| sneak along the path, keep away from the yellow | Kelpie, Patches, four hissers, two chonks and three mousers move to 13,32 | Copy! Everyone, to the trail. I said copy. I feel very professional. |
| patches get back here!! everyone into the bushes | Kelpie, Patches, four hissers, two chonks and three mousers move to 8,14 | New plan! Everyone goes to the north woods. I liked the old one too. But: Already here! Fastest order I ever carried out. |
| kelpie go pick her up | Kelpie, Patches, four hissers, two chonks and three mousers hold position | Not one step. Everyone holds. Cats trained their whole lives for this. |
| stand by Patches | four hissers and two chonks move to 6,31; *everyone but Patches protects Patches* | Everyone else sticks to Patches like fur to a sofa. |

## skirmish

What somebody shouts who builds a base for the first time

Mine: four pawdlers, two nuisances, two hissers and two chonks. Theirs in sight: nobody; out of sight: 10. Places: the east lake, the west lake, the bridge, the north ruins, the north ruins, the north-east ruins, the north-east ruins, the east ruins, the north-west ruins, the east ruins, the north-west ruins, the south-west ruins, the south ruins, the west ruins, the south ruins, the west ruins, the south-west ruins, the south-west ruins, the south ruins, the north woods, the east woods, the north-east woods, the east woods, the north-west woods, the south-east woods, the north-west woods, the south-west woods, the south-east woods, the south woods, the west woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| two cats fetch berries, two get computer chips | two pawdlers gather at 15,13; two pawdlers gather at 9,14 | Two pawdlers fetch food and two pawdlers fetch GPU cores. |
| box, make more workers | The Box trains a Pawdler | I ordered a pawdler. No returns. |
| cat tree, pump out hissers and nuisances nonstop | Cat Tree trains a Hisser; Cat Tree trains a Nuisance; *more hissers*; *more nuisances* | Training hissers without end and training nuisances without end. I got all of that. I think. Yes. |
| we need more room for cats | build a Litter Box at 12,16 | Building a litter box. One pawdler already lost the manual. |
| we need a cat tree | build a Cat Tree at 12,16 | A cat tree, coming up. I drew the plans. Sorry in advance. |
| no more nuisances please, only hissers from now on | cancel training; Cat Tree trains a Hisser; *more hissers* | Training cancelled and training hissers without end. I love it when it's complicated. |
| pawdlers build another cat tree, no wait, a litter box | build a Litter Box at 12,16 | One pawdler builds a litter box. Hard hats on. There are no hard hats. |
| what should I do now? | a question | I'd try "build a fish market near the food". But I'd try anything. |

## act1_m4_envoy

And on the road

Mine: Kelpie, Patches, eight hissers, two chonks, five nuisances, four ironhides and one mouser. Theirs in sight: three swarmers; out of sight: 3. Places: the highway, the hills, the pass, the pillar, the stream, the north ruins, the north-east ruins, the east ruins, the west ruins, the south-west ruins, the south ruins, the north woods, the south-east woods, the south-east woods, the west woods, the south-west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| off we go, down the highway, chonk in front | two chonks move to 26,13 | The chonks go to the highway. I marked it on the map with a fish. |
| it's a trap! fight back! | Kelpie, Patches, eight hissers, two chonks, five nuisances, four ironhides and one mouser attack-move to 12,20 | Everyone would like a word with the nearest swarmer. The word is "hiss". |
| CHARGE! attack everything between us and the pillar | Kelpie, Patches, eight hissers, two chonks, five nuisances, four ironhides and one mouser attack-move to 12,20 | 22 of us, three of them. I like our number better. It's bigger. |
| kelpie, run to the pillar, rest of you stay with her | Kelpie move to 60,20; six hissers, one chonk, three nuisances, four ironhides and one mouser move to 7,21; *everyone but Kelpie protects Kelpie* | Kelpie goes to the pillar and everyone else protects Kelpie. A plan with parts! I'm so proud. |

## act4_m14_junkyard_fort

Shouted at raccoons

Mine: Kelpie, King Ringtail, four bandits, one titan, two grease monkeys, one glitch and five scroungers. Theirs in sight: two dustclaws; out of sight: 2. Places: the North Heap, the East Graveyard, the South Pit, the Dumpster, Zip, the north ruins, the east ruins, the south-east ruins, the east ruins, the north-west ruins, the south-east ruins, the south-east ruins, the west ruins, the west ruins, the south-west ruins, the north woods, the north-east woods, the east woods, the east woods, the north-west woods, the west woods, the south-east woods, the south woods, the west woods, the hill.

| You type | It becomes | Le Chat says |
|---|---|---|
| king, go stand by the north sign | King Ringtail attack-move to 26,18 | King Ringtail goes north and stands there looking large. (I skipped "sign".) |
| everybody smack those birds or whatever they are! | Kelpie, King Ringtail, four bandits, one titan, two grease monkeys, one glitch and five scroungers attack-move to 24,25 | Attack! I like this one. Everyone is on the nearest dustclaw. |
| bandits hit the purple ones | four bandits attack-move to 24,25 | Four of us, two of them. I like our number better. It's bigger. |
| somebody throw up a chop shop by the dumpster | build a Chop Shop at 31,28 | Building a chop shop. One scrounger already lost the manual. |
| put another tower up in the north | build a Tetanus Tower at 18,19 | A tetanus tower, coming up. I drew the plans. Sorry in advance. |
| fix up the north heap, it got smashed | nothing | We don't mend houses. We build new ones and don't talk about the old ones. |
| more scroungers! we need hands | nothing | No room for a scrounger: 0 of 0 beds taken. Build a trash pile. |
| all fighters run down to the pit and guard zip | Kelpie, King Ringtail, four bandits, one titan, two grease monkeys and one glitch move to 29,38; *everyone still on the way* | Everyone goes to the South Pit, then guards Zip. |
| all scroungers get scrap | nothing | I don't see food on this map. I'd have eaten it. |
| another tower in the east graveyard please | build a Tetanus Tower at 47,24 | One scrounger builds a tetanus tower. Hard hats on. There are no hard hats. |
| now everybody up north, kill those pigs | Kelpie, King Ringtail, four bandits, one titan, two grease monkeys, one glitch and five scroungers move to 24,21; *everyone still on the way* | Everyone goes north, then attacks the nearest dustclaw. I love it when it's complicated. |

## act4_m15_iron_tide

The raccoons under siege

Mine: Kelpie, King Ringtail, six bandits, two titans, three grease monkeys, one glitch and five scroungers. Theirs in sight: three ironhides and one dustclaw; out of sight: 4. Places: the North Heap, the East Graveyard, the South Pit, the Dumpster, Zip, the north ruins, the east ruins, the south-east ruins, the east ruins, the north-west ruins, the south-east ruins, the south-east ruins, the west ruins, the west ruins, the south-west ruins, the north woods, the north-east woods, the east woods, the east woods, the north-west woods, the west woods, the south-east woods, the south woods, the west woods, the hill.

| You type | It becomes | Le Chat says |
|---|---|---|
| make me two titans and three wreckers | nothing | No room for a titan: 0 of 0 beds taken. Build a trash pile. |
| everybody but the scroungers get to the pit and kick those badgers out | Kelpie, King Ringtail, six bandits, two titans, three grease monkeys and one glitch move to 29,38; *everyone still on the way* | Everyone goes to the South Pit, then attacks the nearest ironhide. |
| everybody get those armadillos at the back | Kelpie, King Ringtail, six bandits, two titans, three grease monkeys, one glitch and five scroungers attack-move to 17,16 | On it. Everyone attacks the nearest ironhide. This is exciting! For me. Stressful for you. Sorry! |
| fighters stay by the north heap | Kelpie, King Ringtail, six bandits, two titans, three grease monkeys and one glitch attack-move to 17,13 | Everyone goes to the North Heap and stands there looking large. |
| these five sneak around and jump the big guns from behind | Kelpie, King Ringtail, six bandits, two titans, three grease monkeys, one glitch and five scroungers move to 17,21; *everyone still on the way* | Everyone goes around, south-west. They'll never look there. They might. They won't. But: Selected ones? Not today. There's Kelpie, King Ringtail, six bandits, two titans, three grease monkeys, one glitch and five scroungers, though! (I skipped "jump".) |
| titan and bandit, sneak round and pick up kelpie | six bandits and two titans move to 22,16; *the bandits and the titans still on the way*; *the bandits and the titans still on the way* | The titans and the bandits go around, south-east, then protect Kelpie. A plan with parts! I'm so proud. |
| scroungers, now build three towers up at north heap | build a Tetanus Tower at 17,17; build a Tetanus Tower at 21,13 | Building two tetanus towers. Two scroungers already lost the manual. You said three; it's two: 20 GPU each and 10 left. |

## act4_m17_long_retreat

Zip walks by himself, and can be named

Mine: Kelpie, Jinx, King Ringtail, one ironhide, three scroungers, four bandits, two titans, three grease monkeys and one wrecker. Theirs in sight: six nuisances; out of sight: 0. Places: the first gap, the hollow, the bridge, the swamp, Zip, the road, the north-west lake, the south-east lake, the river, the north-west ford, the south-east ford, the north-east ruins, the east ruins, the south-east ruins, the west ruins, the south-west ruins, the south ruins.

| You type | It becomes | Le Chat says |
|---|---|---|
| guard the prototype | Kelpie, Jinx, King Ringtail, one ironhide, four bandits, two titans, three grease monkeys and one wrecker attack-move to 20,13 | Everyone guards Zip. Nobody gets past. Almost nobody. Nobody. |
| stay close to zip and watch his back | Kelpie, Jinx, King Ringtail, one ironhide, four bandits, two titans, three grease monkeys and one wrecker attack-move to 20,13; *everyone still on the way* | Everyone guards Zip, then holds. That's practically tactics. |
| everybody run south with zip! | Kelpie, Jinx, King Ringtail, one ironhide, three scroungers, four bandits, two titans, three grease monkeys and one wrecker move to 24,22 | Everyone goes south. No questions. I asked them not to have any. |
| run for it! everyone back to the hollow | Kelpie, Jinx, King Ringtail, one ironhide, four bandits, two titans, three grease monkeys and one wrecker move to 20,18; Kelpie, Jinx, King Ringtail, one ironhide, three scroungers, four bandits, two titans, three grease monkeys and one wrecker move to 16,48 | Everyone goes back and everyone goes to the hollow. |
| everybody to the bridge, move it | Kelpie, Jinx, King Ringtail, one ironhide, three scroungers, four bandits, two titans, three grease monkeys and one wrecker move to 20,70 | Everyone goes to the bridge. If anybody asks, it was my idea. It was yours. |

## act1_m1_pond_defense

Two more players, one of them on a phone

Mine: Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers. Theirs in sight: four swarmers; out of sight: 3. Places: the North Pond, the East Pond, Lily Pond, the ruins, the north woods, the north-east woods, the east woods, the west woods, the south woods, the west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| get on the stone tiles you idiots | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 36,18 | Everyone, to the ruins! I have a good feeling about this. I always do. (I skipped "idiots".) |
| all of you bite the boss in the ankles | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack the swarmer at 13,18 | Whichever swarmer looks most in charge. Yes. Everyone will have a word. (I skipped "ankles".) |
| the two new guys guard the north pond | one nuisance and one mouser attack-move to 14,11 | One nuisance and one mouser guard the North Pond. The fish have been informed. |
| everybody rip that mouse general to pieces | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack-move to 13,18 | 28 of us, four of them. I like our number better. It's bigger. |
| theres a mouse eating the north pond, go eat it | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack-move to 13,18 | Everyone charges! Faster, too, because you yelled. |
| shut him up before he screams | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers attack-move to 13,18 | Still attacking! More, though. Everyone at the nearest swarmer. |
| everybody get back to patches and wake him up | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 9,20; *everyone still on the way* | Everyone goes to Patches, then holds. That's practically tactics. |
| patches, take the rest to lily pond | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 13,26 | Paws in motion! Everyone goes to Lily Pond. |
| cats at north pond go to lily pond too | Kelpie, Patches, nine hissers, two chonks, 13 nuisances and two mousers move to 13,26 | Everyone goes to Lily Pond. Nobody has to get wet. I promised. |

## act1_m3_counter_raid

Who follows whom

Mine: Kelpie, Patches, four chonks, one Commander Felix Nine, six nuisances and four hissers. Theirs in sight: six swarmers; out of sight: 0. Places: the bridge, the first tunnel, the second tunnel, the canyon, their camp, the north-east river, the south-west river, the east ruins, the north ruins, the east ruins, the south-west ruins, the west ruins, the south ruins, the east woods, the north woods, the west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| fat ones first, then the spitters, over the bridge | four chonks and four hissers attack-move to 18,20 | The chonks and the hissers take the bridge. It was practically ours already. |
| chonks go first over the bridge | four chonks attack-move to 18,20 | The chonks go to the bridge and argue with whoever sits there. |
| everybody follow | Kelpie, Patches, one Commander Felix Nine, six nuisances and four hissers move to 17,20; *13 of you follow the chonks* | 13 of you go after the chonks like ducklings. Armed ducklings. |
| no! straight to kelpie, all of you | Kelpie, Patches, four chonks, one Commander Felix Nine, six nuisances and four hissers move to 6,20 | Copy! Everyone, to Kelpie. I said copy. I feel very professional. |
| everybody go back and rescue kelpie | four chonks, one Commander Felix Nine, three nuisances and one hisser move to 8,20; *everyone but Kelpie protects Kelpie* | Nobody touches Kelpie. Everyone else is on it. |
| mech and chonks save kelpie! | four chonks and one Commander Felix Nine move to 8,20; *Felix and the chonks protect Kelpie* | Felix and the chonks protect Kelpie, who will pretend not to need it. |

## act1_m2_dead_drop, step 2

A sneaking mission

Mine: Kelpie, Patches, four hissers, two chonks and three mousers. Theirs in sight: one swarmer; out of sight: 1. Places: the clearing, the ridge, the stream, the trail, the post, the patrol, the north ruins, the east ruins, the west ruins, the south ruins, the north woods, the north-east woods, the east woods, the south-east woods, the west woods, the south woods, the west woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| follow the arrow but keep to the trees | Kelpie, Patches, four hissers, two chonks and three mousers move to 16,22 | Everyone goes to the arrow. I've informed the paws. |
| climb up that hill kitties | Kelpie, Patches, four hissers, two chonks and three mousers move to 36,11 | Copy! Everyone, to the ridge. I said copy. I feel very professional. |

## skirmish

The base of somebody else

Mine: four pawdlers, two nuisances, two hissers and two chonks. Theirs in sight: nobody; out of sight: 10. Places: the east lake, the west lake, the bridge, the north ruins, the north ruins, the north-east ruins, the north-east ruins, the east ruins, the north-west ruins, the east ruins, the north-west ruins, the south-west ruins, the south ruins, the west ruins, the south ruins, the west ruins, the south-west ruins, the south-west ruins, the south ruins, the north woods, the east woods, the north-east woods, the east woods, the north-west woods, the south-east woods, the north-west woods, the south-west woods, the south-east woods, the south woods, the west woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| one of the builders go dig up those green chips | one pawdler gather at 9,14 | GPU cores! One pawdler is on it. Working animals. A rare sight. |
| make another worker | The Box trains a Pawdler | I ordered a pawdler. No returns. |
| train two more builders | The Box trains a Pawdler; The Box trains a Pawdler | Two pawdlers, coming up! Everyone gets a hat. There is no hat. |
| two cats get gpu | two pawdlers gather at 9,14 | Two pawdlers fetch GPU cores. World domination runs on this. |
| we need more beds, build a litter box | build a Litter Box at 12,16 | A litter box, coming up. I drew the plans. Sorry in advance. |
| everyone who isnt fighting: get fish | four pawdlers gather at 15,13 | Fish! The pawdlers are on it. Working animals. A rare sight. |

## act1_m4_envoy

To the pillar

Mine: Kelpie, Patches, eight hissers, two chonks, five nuisances, four ironhides and one mouser. Theirs in sight: three swarmers; out of sight: 3. Places: the highway, the hills, the pass, the pillar, the stream, the north ruins, the north-east ruins, the east ruins, the west ruins, the south-west ruins, the south ruins, the north woods, the south-east woods, the south-east woods, the west woods, the south-west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| onward to the pass my little warriors | Kelpie, Patches, eight hissers, two chonks, five nuisances, four ironhides and one mouser move to 44,20 | Yes. Everyone, to the pass, now. Well, soon. Legs are short. |
| everybody to the pillar, protect kelpie | Kelpie, Patches, eight hissers, two chonks, five nuisances, four ironhides and one mouser move to 60,20; *everyone still on the way* | Everyone goes to the pillar, then protects Kelpie. That's practically tactics. |
| hissers behind the chonks | eight hissers move to 25,20; *the hissers follow the chonks* | The hissers go after the chonks like ducklings. Armed ducklings. |

## skirmish

Without a verb

Mine: four pawdlers, two nuisances, two hissers and two chonks. Theirs in sight: nobody; out of sight: 10. Places: the east lake, the west lake, the bridge, the north ruins, the north ruins, the north-east ruins, the north-east ruins, the east ruins, the north-west ruins, the east ruins, the north-west ruins, the south-west ruins, the south ruins, the west ruins, the south ruins, the west ruins, the south-west ruins, the south-west ruins, the south ruins, the north woods, the east woods, the north-east woods, the east woods, the north-west woods, the south-east woods, the north-west woods, the south-west woods, the south-east woods, the south woods, the west woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| and a server rack | build a Server Rack at 12,16 | One pawdler builds a server rack. Hard hats on. There are no hard hats. |
| two litter boxes | build a Litter Box at 12,16; build a Litter Box at 12,8 | Two litter boxes, coming up. I drew the plans. Sorry in advance. |

## act2_m5_false_front

Who goes and who stays

Mine: Kelpie, Ironjaw, four wardens, five ironhides, two dustclaws and one cragback. Theirs in sight: four rookclaws and one sentinel; out of sight: 5. Places: Core Tap, Lower valley, Middle valley, Top of the pass, Eastern ledge, South gate, the red marks, the river, the north-west ruins, the south ruins, the north-east woods, the south-east woods, the south-west woods, the east hill, the west hill.

| You type | It becomes | Le Chat says |
|---|---|---|
| kelpie take half of them and check out those birds, the rest guard the core tap | two ironhides, one warden and two dustclaws move to 22,35; Kelpie, three ironhides, two wardens and two dustclaws move to 23,34; Ironjaw, two wardens, two ironhides and one cragback attack-move to 24,39; *seven of you follow Kelpie* | Seven of you follow Kelpie, eight of you scout the nearest rookclaw and six of you guard Core Tap. |
| kelpie and half of them go to the core tap | Kelpie, two wardens and one cragback attack-move to 24,39 | We want Core Tap. Four of you go there claws first. |
| check out those birds | one dustclaw move to 23,34 | One dustclaw will be my eyes at the nearest rookclaw. Mine are mostly made up. |

## act2_m6_triangulation

Listening

Mine: Kelpie, Ironjaw, eight ironhides, three wardens and two cragbacks. Theirs in sight: three rookclaws and one sentinel; out of sight: 4. Places: Middle, Core Tap, Food store, Tunnel gate, Masts, Sett road, the listen, the north-east pond, the north-west pond, the south pond, the east woods, the west woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| somebody fetch kelpie, quick | *one ironhide protects Kelpie* | One ironhide protects Kelpie, who will pretend not to need it. |
| kelpie run up and peek at the next birds | Kelpie move to 22,22 | Kelpie goes to the nearest sentinel to have a look. Quiet paws. |
| badgers back to the middle, kelpie go listen in the east | eight ironhides, three wardens and two cragbacks attack-move to 27,24; Kelpie move to 36,14 | 13 of you take Middle and Kelpie scouts east. I got all of that. I think. Yes. |

## skirmish

The Ford

Mine: four pawdlers, two nuisances, two hissers and two chonks. Theirs in sight: nobody; out of sight: 10. Places: the east lake, the west lake, the bridge, the north ruins, the north ruins, the north-east ruins, the north-east ruins, the east ruins, the north-west ruins, the east ruins, the north-west ruins, the south-west ruins, the south ruins, the west ruins, the south ruins, the west ruins, the south-west ruins, the south-west ruins, the south ruins, the north woods, the east woods, the north-east woods, the east woods, the north-west woods, the south-east woods, the north-west woods, the south-west woods, the south-east woods, the south woods, the west woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| what is the difference between a nuisance and a hisser? | a question | A nuisance: fast and annoying. Goes around. A hisser: fights from afar. Keep something fat in front of it. |
| keep training hissers and nuisances until we have 10 fighters | Cat Tree trains a Hisser; Cat Tree trains a Nuisance; *more hissers until we have ten*; *more nuisances until we have ten* | Training hissers until we have ten and training nuisances until we have ten. |
| keep training workers until we have 12 | The Box trains a Pawdler; *more pawdlers until we have twelve* | Pawdlers until we have twelve. I love it when it's a number. |
| put 3 idle workers on the berries | three pawdlers gather at 15,13 | Food! Three pawdlers are on it. Working animals. A rare sight. |
| everybody attack the mouse base together | two nuisances, two hissers and two chonks attack-move to 84,84 | Everyone takes their base. It was practically ours already. |
| how do I beat badgers? | a question | Badgers are thick and slow. Shoot from afar, all at one, and bring everybody. Hissers are good for that. |
| how do we beat them | a question | Mice come by the dozen and break like biscuits. Big ones in front, spitters behind. Hissers are good for that. |
| gather the army in the middle | two nuisances, two hissers and two chonks move to 48,48 | All in one pile. Everyone goes to the middle. |
| gather the hissers in the middle | two hissers move to 48,48 | Group hug! The hissers go to the middle. |
| one worker on the gpu, two on the berries | one pawdler gather at 9,14; two pawdlers gather at 15,13 | One pawdler fetches GPU cores and two pawdlers fetch food. That's practically tactics. |
| half the workers on the chips, the others on the fish | two pawdlers gather at 9,14; two pawdlers gather at 15,13 | Two pawdlers fetch GPU cores and two pawdlers fetch fish. Felix would nod. Slightly. |
| the other pawdlers gather food | two pawdlers gather at 15,13 | Two pawdlers fetch food. World domination runs on this. |
| what is good against frogs? | a question | Frogs grow back. All on one, then the next. Never by halves. Chonks are good for that. |

## prologue

The ruins

Mine: Kelpie, six nuisances and eight hissers. Theirs in sight: one monkey; out of sight: 0. Places: the ruins, the bridge, the taser rod, the river, the north-east ford, the south-west ford, the south-west ruins, the north woods, the east woods, the north woods, the east woods, the west woods, the south woods, the west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| everybody take the ruins | Kelpie, six nuisances and eight hissers attack-move to 32,15 | Everyone goes to the ruins and argues with whoever sits there. |
| stay in the ruins and fight the monkeys | Kelpie, six nuisances and eight hissers attack-move to 30,13 | The ruins is now the safest place I know. Everyone goes there and stays. |

## act1_m4_envoy

The highway

Mine: Kelpie, Patches, eight hissers, two chonks, five nuisances, four ironhides and one mouser. Theirs in sight: three swarmers; out of sight: 3. Places: the highway, the hills, the pass, the pillar, the stream, the north ruins, the north-east ruins, the east ruins, the west ruins, the south-west ruins, the south ruins, the north woods, the south-east woods, the south-east woods, the west woods, the south-west woods, the south woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| follow the highway, attack anything on the way | Kelpie, Patches, eight hissers, two chonks, five nuisances, four ironhides and one mouser attack-move to 26,13 | The highway: ours in a minute. Or two. I'm less good at minutes. Everyone is going. |

## skirmish

The Dumpster

Mine: four pawdlers, two nuisances, two hissers and two chonks. Theirs in sight: nobody; out of sight: 10. Places: the east lake, the west lake, the bridge, the north ruins, the north ruins, the north-east ruins, the north-east ruins, the east ruins, the north-west ruins, the east ruins, the north-west ruins, the south-west ruins, the south ruins, the west ruins, the south ruins, the west ruins, the south-west ruins, the south-west ruins, the south ruins, the north woods, the east woods, the north-east woods, the east woods, the north-west woods, the south-east woods, the north-west woods, the south-west woods, the south-east woods, the south woods, the west woods.

| You type | It becomes | Le Chat says |
|---|---|---|
| keep building nuisances and hissers until I say stop | Cat Tree trains a Nuisance; Cat Tree trains a Hisser; *more nuisances*; *more hissers* | Training nuisances without end and training hissers without end. |

320 sentences, 298 of them understood and done or answered.
