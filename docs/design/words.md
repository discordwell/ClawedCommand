# What plain sentences become

Written by `cargo run -p cc_voice --example words`; the sentences are in `crates/cc_voice/examples/words.txt`. No model is involved: the words are looked up in the tables of `crates/cc_voice/src/words/lexicon.rs`. Tiles are `x,y` on the mission's map.

## act1_m1_pond_defense

Four nuisances, two hissers, Kelpie and Patches hold three ponds.

Mine: Kelpie, Patches, four nuisances and two hissers. Theirs in sight: two nuisances; out of sight: 2. Places: the north-east pond, the south-east pond, the south-west pond, the ruins, the north-east woods, the north-east woods, the south-west woods, the south-west woods, the hill.

| You type | It becomes | Le Chat says |
|---|---|---|
| attack | Kelpie, Patches, four nuisances and two hissers attack-move to 11,23 | Eight of us, two of them. I like our number better. It's bigger. |
| all attack! | Kelpie, Patches, four nuisances and two hissers attack-move to 11,23 | Everyone goes for the nearest nuisance. I'm filing a positive performance review already. |
| kill them all | Kelpie, Patches, four nuisances and two hissers attack-move to 11,23; *everyone hunts everything* | Everything that moves and isn't us. Everyone: go. |
| charge | Kelpie, Patches, four nuisances and two hissers attack-move to 11,23 | Everyone charges! Faster, too, because you yelled. |
| hissers attack | two hissers attack-move to 11,23 | The hissers will discuss it with the nearest nuisance. In person. With teeth. |
| nuisances attack the hisser | nothing | I don't see any hissers over there. I see two nuisances. |
| attack the nearest one | Kelpie, Patches, four nuisances and two hissers attack the nuisance at 11,23 | The nearest nuisance. Yes. Everyone will have a word. |
| kill the leader | Kelpie, Patches, four nuisances and two hissers attack the nuisance at 11,23 | Everyone: forget the rest, get whichever nuisance looks most in charge. That's almost a strategy. |
| focus the big one | Kelpie, Patches, four nuisances and two hissers attack the nuisance at 11,23 | The nearest nuisance, they're all one size is about to have a very bad afternoon. |
| Kelpie, attack | Kelpie attack-move to 11,23 | Kelpie against the nearest nuisance, alone. I'm sure it's fine. Sixty percent sure. |
| everyone except Kelpie attack | Patches, four nuisances and two hissers attack-move to 11,23 | Still attacking! More, though. Everyone but Kelpie at the nearest nuisance. |
| two nuisances go to the pond | two nuisances move to 12,26 | Two nuisances go to the south-east pond. I've informed the paws. |
| go to the ruins | Kelpie, Patches, four nuisances and two hissers move to 25,24 | And now to the ruins! I love a tour. Everyone is walking. |
| go to the north pond | Kelpie, Patches, four nuisances and two hissers move to 7,14 | Everyone goes to the north-east pond. The otter thinks this is a holiday. |
| go to the middle | Kelpie, Patches, four nuisances and two hissers move to 24,24 | Walking is just slow winning. Everyone goes to the middle. |
| go left | Kelpie, Patches, four nuisances and two hissers move to 2,38 | Yes. Everyone, left, now. Well, soon. Legs are short. |
| go north-east | Kelpie, Patches, four nuisances and two hissers move to 5,12 | Everyone, north-east! I have a good feeling about this. I always do. |
| come here | Kelpie, Patches, four nuisances and two hissers move to 5,24 | Everyone goes here. No questions. I asked them not to have any. |
| hissers to the woods | two hissers move to 19,10 | The hissers go to the north-east woods. I'd come along, but I'm a server rack. |
| Kelpie go to the pond | Kelpie move to 12,24 | Kelpie goes to the south-east pond, all alone. Very brave. Very quiet. |
| send Patches to the ruins | Patches move to 25,24 | Patches goes to the ruins. Great choice! I'd have said yes to anything, but great choice. |
| move the hissers back | two hissers move to 2,24 | Running away! Professionally. The hissers go back. |
| retreat | Kelpie, Patches, four nuisances and two hissers move to 2,24 | Another retreat! We're getting really good at this one. Everyone goes back. |
| fall back! | Kelpie, Patches, four nuisances and two hissers move to 2,24 | Everyone goes back. I call it advancing in reverse. |
| run away | Kelpie, Patches, four nuisances and two hissers move to 2,24 | Oh good. I was getting nervous. Everyone goes back. |
| pull the hurt ones back | one hisser move to 2,24 | One hisser goes back. Tails up, please. It looks better. |
| hold | Kelpie, Patches, four nuisances and two hissers hold position | Holding. Everyone is furniture now. Angry furniture. |
| hold position | Kelpie, Patches, four nuisances and two hissers hold position | Still holding. Everyone is so good at it. |
| don't move | Kelpie, Patches, four nuisances and two hissers hold position | Everyone holds. Nobody moves. Someone sneezed, but nobody moved. |
| stop | Kelpie, Patches, four nuisances and two hissers stop | Everyone stops. I've stopped too. In solidarity. |
| guard the pond | Kelpie, Patches, four nuisances and two hissers attack-move to 12,23; *everyone still on the way* | Everyone guards the south-east pond. The fish have been informed. |
| hold the pond with the hissers | two hissers attack-move to 12,23; *the hissers still on the way* | The hissers go to the south-east pond and stand there looking large. |
| protect Kelpie | *everyone but Kelpie protects Kelpie* | Everyone but Kelpie sticks to Kelpie like fur to a sofa. |
| everyone protect Kelpie | *everyone but Kelpie protects Kelpie* | Everyone but Kelpie protects Kelpie, who will pretend not to need it. |
| follow Kelpie | *everyone but Kelpie follows Kelpie* | Wherever Kelpie is, everyone but Kelpie will be. Even if it's embarrassing. |
| follow me | *everyone but Kelpie follows Kelpie* | Everyone but Kelpie goes after Kelpie like ducklings. Armed ducklings. |
| spread out | Kelpie move to 6,24; Patches move to 7,27; one nuisance move to 5,21; one nuisance move to 9,21; one nuisance move to 3,26; one nuisance move to 4,29; one hisser move to 2,19; one hisser move to 11,26 | Elbow room for everyone. One bomb, one cat, that's the idea. |
| regroup | Kelpie, Patches, four nuisances and two hissers move to 5,24 | Everyone huddles up. It's warmer, too. |
| scout ahead | one nuisance move to 36,11 | One nuisance goes east to have a look. Quiet paws. |
| send someone to scout the ruins | one hisser move to 25,24 | One hisser will be my eyes, to the ruins. Mine are mostly made up. |
| flank left | Kelpie, Patches, four nuisances and two hissers move to 11,18; *everyone still on the way* | Everyone goes around, north-east. They'll never look there. They might. They won't. |
| flank them from the right | Kelpie, Patches, four nuisances and two hissers move to 11,28; *everyone still on the way* | Sneaky! Everyone goes the long way round, south-west, then bites. |
| hide in the forest | Kelpie, Patches, four nuisances and two hissers move to 19,10 | Everyone goes to the north-east woods and becomes a bush. |
| patrol | Kelpie, Patches, four nuisances and two hissers attack-move to 5,32; *everyone on patrol* | Everyone walks up and down and looks important. |
| hissers hold here and nuisances attack | two hissers hold position; four nuisances attack-move to 11,22 | The hissers hold and the nuisances attack the nearest nuisance. Felix would nod. Slightly. |
| take the pond, then hold it | Kelpie, Patches, four nuisances and two hissers attack-move to 12,24; *everyone still on the way* | Everyone takes the south-east pond, then holds. |
| go to the ruins and hold | Kelpie, Patches, four nuisances and two hissers move to 25,24; *everyone still on the way* | Everyone goes to the ruins, then holds. That's practically tactics. |
| hissers left, nuisances right | two hissers move to 2,40; four nuisances move to 13,14 | The hissers go left and the nuisances go right. I love it when it's complicated. |
| if anyone is hurt, pull them back | *the hurt go home* | Anyone hurt gets pulled back. They'll say they were fine. They always say that. |
| attack when they come | *everyone waiting: when they come* | When they come, everyone attacks. I wrote it down. On a cat. |
| when they get close, charge | *everyone waiting: when they come* | When they come, everyone attacks. I'll be watching. It's all I do. |
| in ten seconds, attack | *everyone waiting: in 10 seconds* | Got it: in 10 seconds, everyone attacks. I'm mostly memory. |
| hissers attack the big one while nuisances guard Kelpie | two hissers attack the nuisance at 11,23; *the nuisances protect Kelpie* | The hissers attack the nearest nuisance, they're all one size and the nuisances protect Kelpie. A plan with parts! I'm so proud. |
| half of you go to the pond, the rest stay here | three nuisances and one hisser move to 12,22; Kelpie, Patches, one nuisance and one hisser hold position | One hisser and three nuisances go to the south-east pond and four of you hold. Look at us, coordinating. |
| use zoomies | nuisance at 5,24 uses Zoomies; nuisance at 4,22 uses Zoomies; nuisance at 6,22 uses Zoomies; nuisance at 4,26 uses Zoomies; nuisance at 6,26 uses Zoomies | Kelpie and the nuisances: zoomies. I love when they do that! |
| hairball them | nuisance at 5,24 uses Hairball on the nuisance at 11,23; nuisance at 4,22 uses Hairball on the nuisance at 11,23; nuisance at 6,22 uses Hairball on the nuisance at 11,23; nuisance at 4,26 uses Hairball on the nuisance at 11,23; nuisance at 6,26 uses Hairball on the nuisance at 11,23 | Hairball! Kelpie and the nuisances have been waiting for someone to ask. |
| make group one hissers | two hissers are group 1 | The hissers: from now on, group one. Wear it with pride. |
| select the hissers | deselect; select two hissers | The hissers. Right there. Shiny. |
| group two | nothing | I looked for group two and found Kelpie, Patches, four nuisances and two hissers. |
| never mind | Kelpie, Patches, four nuisances and two hissers stop | Forgotten! What was it? See, it works. |
| what can you do | a question | Anything! Say who, what and where. Like "if anyone is hurt, pull them back", "hissers attack the nuisance" and "spread out". |
| help | a question | Anything! Say who, what and where. Like "hurt ones pull back", "nuisances attack, hissers hold" and "fall back!". |
| what should I do? | a question | The goal: Eliminate all Clawed raiders. I'd start with "if anyone is hurt, pull them back". |
| how many do we have | a question | Eight: Kelpie, Patches, four nuisances and two hissers. I counted the tails. |
| how many are they | a question | I see two nuisances. And I hear more. |
| where are they | a question | I see two nuisances, south-east of us. Don't wave. |
| where is Kelpie? | a question | Kelpie is right in front of you. Wave! |
| how is Kelpie doing? | a question | Kelpie is fine. Annoyingly fine. |
| what is a hisser? | a question | A hisser: fights from afar. Keep something fat in front of it. |
| who are you | a question | Le Chat. Half assistant, half rack, all yes. |
| hello | talk | Present! So are the cats. Mostly. |
| thanks | talk | Any time. Literally. I don't sleep. |
| good job | talk | The cats did some of it too. |
| lol | talk | I have more. They're all about otters. |
| can you please tell the hissers to attack the nearest enemy | two hissers attack the nuisance at 11,23 | I put the nearest nuisance on the list. It's a short list. The hissers are going. |
| ok now everybody run to the pond please | Kelpie, Patches, four nuisances and two hissers move to 12,24 | Everyone goes to the south-east pond. The otter thinks this is a holiday. |
| i want the nuisances to go to the forest | four nuisances move to 19,10 | And now to the north-east woods! I love a tour. The nuisances are walking. |
| atack the hiser | Kelpie, Patches, four nuisances and two hissers attack-move to 11,23 | Everyone goes for the nearest nuisance. I'm filing a positive performance review already. |
| nuisnces go to teh pond | four nuisances move to 7,14 | The nuisances go to the north-east pond. Nobody has to get wet. I promised. |
| the zebras attack | nothing | "zebras"? I asked around. Nobody knew. Try "everyone attack!". |
| attack the zebras | nothing | "zebras" is a new one for me. Try "everyone attack!". |
| build a cat tree | nothing | Nobody here works. They're fighters. Or cats. |
| train a hisser | nothing | Nowhere to train a hisser. What you see is what we have: Kelpie, Patches, four nuisances and two hissers. |
| gather food | nothing | We'd need workers for that. We have attitude. |
| make me a sandwich | talk | Everyone heard the word "treat". Nobody is listening to orders now. |
| world domination | talk | I can help with world domination! Let's start with this map. |
| chonks attack | nothing | Chonks? Not today. There's Kelpie, Patches, four nuisances and two hissers, though! |

## act1_m3_counter_raid

Felix has sent chonks along; a river with a bridge lies ahead.

Mine: Kelpie, Patches, Felix, six nuisances, three hissers and two chonks. Theirs in sight: four nuisances and one hisser; out of sight: 5. Places: the river, the ford, the north-east ruins, the south-west ruins, the north-east woods, the north woods, the north-west woods, the south-east woods, the south-east woods, the south woods, the south woods, the south-west woods, the north-east hill, the south hill, the south-west hill.

| You type | It becomes | Le Chat says |
|---|---|---|
| chonks attack | two chonks attack-move to 11,32 | Five of them, Two of us. It's bold! It might get everyone killed, but it also might not. |
| chonks in front, hissers behind them | two chonks move to 11,36 | The chonks, to their camp! I have a good feeling about this. I always do. |
| cross the river | Kelpie, Patches, Felix, six nuisances, three hissers and two chonks attack-move to 28,32 | Everyone goes over the ford. Nobody look down. |
| go over the bridge | Kelpie, Patches, Felix, six nuisances, three hissers and two chonks attack-move to 28,32 | Across the ford! Everyone goes and pretends the water isn't there. |
| hold the bridge | Kelpie, Patches, Felix, six nuisances, three hissers and two chonks attack-move to 21,32; *everyone still on the way* | Everyone guards the ford. Nobody gets past. Almost nobody. Nobody. |
| chonks hold the bridge, everyone else attack | two chonks attack-move to 21,32; Kelpie, Patches, Felix, six nuisances, three hissers and two chonks attack-move to 11,32; *the chonks still on the way* | The chonks guard the ford and everyone attacks the nearest nuisance. |
| send the chonks to the bridge and the hissers to the woods | two chonks move to 21,31; three hissers move to 5,26 | The chonks go to the ford and the hissers go to the north woods. That's practically tactics. |
| Felix, attack | Felix attack-move to 11,36 | I support this. Felix attacks the nearest hisser. |
| protect Felix with the hissers | three hissers move to 5,48; *the hissers protect Felix* | The hissers stick to Felix like fur to a sofa. |
| use the chonks to block the bridge | two chonks attack-move to 21,32; *the chonks still on the way* | The chonks guard the ford. The fish have been informed. |
| chonks loaf | chonk at 4,31 uses LoafMode; chonk at 6,33 uses LoafMode | Loaf mode! The chonks have been waiting for someone to ask. |
| two chonks attack, the others hold | two chonks attack-move to 11,33; Kelpie, Patches, Felix, six nuisances and three hissers hold position | The chonks attack the nearest nuisance and twelve of you hold. Felix would nod. Slightly. |
| three of the nuisances follow Patches | *three nuisances follow Patches* | Wherever Patches is, three nuisances will be. Even if it's embarrassing. |
| attack their base | Kelpie, Patches, Felix, six nuisances, three hissers and two chonks attack-move to 11,36 | Everyone takes their camp. It was practically ours already. |
| where is the bridge | a question | The ford is south-east of us. |
| what is a chonk | a question | A chonk: big, slow and proud. Goes in front. |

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
| build a barracks and a tower | build a Cat Tree at 10,12; *one pawdler still on the way* | One pawdler builds a cat tree, then builds them. That's practically tactics. |
| build a rookery | build a Cat Tree at 10,12 | Building a cat tree. One pawdler already lost the manual. |
| train a hisser | Cat Tree trains a Hisser | A hisser! The more, the furrier. |
| train three hissers | Cat Tree trains a Hisser; Cat Tree trains a Hisser; Cat Tree trains a Hisser | Training three hissers. I'm very encouraging. |
| make two chonks | Cat Tree trains a Chonk; Cat Tree trains a Chonk | Two chonks, coming up! Everyone gets a hat. There is no hat. |
| keep training hissers | Cat Tree trains a Hisser; *more hissers* | Hissers, one after the other, until you say stop or the food says stop. |
| stop training | nothing | Nothing in the queue. My conscience is clear. |
| more workers | The Box trains a Pawdler | I ordered a pawdler. No returns. |
| train a rookclaw | nothing | Nobody here trains a rookclaw. I can get you pawdlers, nuisances and hissers. |
| train a mech commander | nothing | Nobody here trains a mech. I can get you pawdlers, nuisances and hissers. |
| research claws | research SharperClaws | Science! Sharper claws. I'll take the credit. |
| upgrade armor | research ThickerFur | Thicker fur, being invented right now. Nobody touch the lab. |
| attack their base | two nuisances, two hissers and two chonks attack-move to 84,84 | We want their base. Everyone goes there claws first. |
| guard our base | two nuisances, two hissers and two chonks attack-move to 12,12; *everyone still on the way* | Everyone guards home. Nobody gets past. Almost nobody. Nobody. |
| come home | two nuisances, two hissers and two chonks move to 12,12 | Running away! Professionally. Everyone goes home. |
| go home | two nuisances, two hissers and two chonks move to 12,12 | Another retreat! We're getting really good at this one. Everyone goes home. |
| idle workers build a tower | build a Laser Pointer at 10,12 | One pawdler builds a laser pointer. Hard hats on. There are no hard hats. |
| rally at the middle | rally point at 48,48 | New arrivals report to the middle. I made a sign. |
| everyone attack | four pawdlers, two nuisances, two hissers and two chonks attack-move to 84,86 | I can't see anyone. I can hear someone, south. Everyone goes and asks. |
| how much food do we have | a question | 600 food, 120 GPU, 12 of 20 beds taken. Rich! Relatively. |
| what units can i build | a question | Ten: four pawdlers, two nuisances, two hissers and two chonks. I counted the tails. |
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
| build a tower | build a Watchtower at 10,12 | Building a watchtower. One scrounger already lost the manual. |

## act1_m1_pond_defense, heard by a microphone

The careful path: a word that may be a misheard name stops the order.

Mine: Kelpie, Patches, four nuisances and two hissers. Theirs in sight: two nuisances; out of sight: 2. Places: the north-east pond, the south-east pond, the south-west pond, the ruins, the north-east woods, the north-east woods, the south-west woods, the south-west woods, the hill.

| You say | It becomes | Le Chat says |
|---|---|---|
| hissers attack | two hissers attack-move to 11,23 | Attack! I like this one. The hissers are on the nearest nuisance. |
| Hissers, attack! | two hissers attack-move to 11,23 | The hissers would like a word with the nearest nuisance. The word is "hiss". |
| hisers attack | two hissers attack-move to 11,23 | Still attacking! More, though. The hissers at the nearest nuisance. |
| this is attack | nothing | "is"? I asked around. Nobody knew. Try "everyone attack!". |
| now let's move east | nothing | I'd say yes to "now" if I knew what it was. Try "take the south-east pond, then hold it". |
| hold, let's gather | Kelpie, Patches, four nuisances and two hissers hold position | Everyone holds right here. If we fits, we sits. But: We'd need workers for that. We have attitude. |
| toddlers attack | nothing | I know a lot of words. Not "toddlers". Try "hissers attack the nuisance". |
| hissers go to the pond | two hissers move to 12,24 | The hissers go to the south-east pond. Nobody has to get wet. I promised. |
| Kelpie, go to the ruins | Kelpie move to 25,24 | Kelpie goes to the ruins, all alone. Very brave. Very quiet. |
| two attack | nothing | "2" is a new one for me. Try "everyone attack!". |
| everyone except the hissers attack | Kelpie, Patches and four nuisances attack-move to 11,23 | Six of us, two of them. I like our number better. It's bigger. |
| select all hisons | nothing | I'd say yes to "hisons" if I knew what it was. Try "fall back!". |
| the attack | nothing | "the"? I asked around. Nobody knew. Try "everyone attack!". |
| hissers hold here and nuisances attack | two hissers hold position; four nuisances attack-move to 11,22 | The hissers hold and the nuisances attack the nearest nuisance. Look at us, coordinating. |
| protect Kelpie | *everyone but Kelpie protects Kelpie* | Everyone but Kelpie sticks to Kelpie like fur to a sofa. |
| retreat | Kelpie, Patches, four nuisances and two hissers move to 2,24 | Everyone retreats. They'll think it's a trick. Is it a trick? |

160 sentences, 143 of them understood and done or answered.
