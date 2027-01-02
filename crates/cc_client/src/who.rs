//! Who a unit is to the player: its name, its pictures, its size, and what it
//! is good for.

use bevy::prelude::Component;

use cc_core::components::{HeroIdentity, Look, UnitKind};
use cc_core::hero::{HeroId, hero_slug};

/// A named hero, somebody a mission dressed up, or simply its kind.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Who {
    Hero(HeroId),
    /// King Ringtail, when he comes in his machine (`HeroSpawn::rides`).
    Mech,
    Feral(Feral),
    Kind(UnitKind),
}

/// The monkeys, who are no kind of their own (see [`Look`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Feral {
    Monkey,
    Bruiser,
    PackLeader,
}

impl Who {
    pub fn new(kind: UnitKind, hero: Option<&HeroIdentity>, look: Option<&Look>) -> Self {
        match (hero, look) {
            (Some(h), _) if h.hero_id == HeroId::KingRingtail && kind == UnitKind::JunkyardKing => Who::Mech,
            (Some(h), _) => Who::Hero(h.hero_id),
            (None, Some(Look::FeralMonkey)) => Who::Feral(Feral::Monkey),
            (None, Some(Look::FeralBruiser)) => Who::Feral(Feral::Bruiser),
            (None, Some(Look::PackLeader)) => Who::Feral(Feral::PackLeader),
            (None, Some(Look::As(other))) => Who::Kind(*other),
            (None, Some(Look::Hero(hero))) => Who::Hero(*hero),
            (None, None) => Who::Kind(kind),
        }
    }

    /// Its picture, for a button or a card. On the map it is a puppet made from it.
    pub fn picture(self) -> String {
        format!("{}_idle.png", self.art())
    }

    /// Where its picture is, without the `_idle.png`.
    pub fn art(self) -> String {
        match self {
            Who::Hero(h) => format!("sprites/heroes/{}", hero_slug(h)),
            Who::Mech => "sprites/heroes/ringtail_mech".into(),
            Who::Feral(Feral::Monkey) => "sprites/looks/feral_monkey".into(),
            Who::Feral(Feral::Bruiser) => "sprites/looks/feral_bruiser".into(),
            Who::Feral(Feral::PackLeader) => "sprites/looks/pack_leader".into(),
            Who::Kind(k) => format!("sprites/units/{}", unit_slug(k)),
        }
    }

    /// Marked with a star over its head: one of a kind, worth protecting or worth hunting.
    pub fn is_leader(self) -> bool {
        matches!(self, Who::Hero(_) | Who::Mech | Who::Feral(Feral::PackLeader)) && !self.is_person()
    }

    /// The people of the dreams and the city. They fight nobody, so they get no
    /// ring, no star and no bar.
    pub fn is_person(self) -> bool {
        matches!(
            self,
            Who::Hero(HeroId::KellFisher | HeroId::RexHarmon | HeroId::Lorraine)
        )
    }

    /// Drawn above its shadow.
    pub fn flies(self) -> bool {
        matches!(
            self,
            Who::Hero(HeroId::RexSolstice)
                | Who::Kind(
                    UnitKind::FlyingFox
                        | UnitKind::Rookclaw
                        | UnitKind::Jaycaller
                        | UnitKind::Jayflicker
                )
        )
    }

    /// How large it stands on the map: the side of a square with as much area
    /// as the figure, in map pixels (a tile is 64 by 32).
    pub fn size(self) -> f32 {
        match self {
            Who::Hero(h) => match h {
                HeroId::Kelpie => 43.0,
                HeroId::Patches | HeroId::Thimble => 39.0,
                HeroId::FelixNine | HeroId::KingRingtail => 52.0,
                HeroId::MotherGranite | HeroId::TheEternal => 55.0,
                HeroId::Ironjaw => 50.0,
                HeroId::Jinx => 41.0,
                HeroId::RexSolstice => 54.0,
                // People in the dreams and the city keep the scale of their rooms.
                HeroId::KellFisher | HeroId::RexHarmon | HeroId::Lorraine => 30.0,
            },
            Who::Mech => 70.0,
            Who::Feral(Feral::Monkey) => 34.0,
            Who::Feral(Feral::Bruiser) => 40.0,
            Who::Feral(Feral::PackLeader) => 54.0,
            Who::Kind(k) => kind_size(k),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Who::Hero(h) => match h {
                HeroId::Kelpie => "Kelpie",
                HeroId::FelixNine => "Commander Felix Nine",
                HeroId::Thimble => "Marshal Thimble",
                HeroId::MotherGranite => "Mother Granite",
                HeroId::RexSolstice => "Rex Solstice",
                HeroId::KingRingtail => "King Ringtail",
                HeroId::TheEternal => "The Eternal",
                HeroId::Patches => "Patches",
                HeroId::Ironjaw => "Ironjaw",
                HeroId::Jinx => "Jinx",
                HeroId::KellFisher => "Cmdr. Kell Fisher",
                HeroId::RexHarmon => "Lt. Rex Harmon",
                HeroId::Lorraine => "Lorraine",
            },
            Who::Mech => "King Ringtail",
            Who::Feral(Feral::Monkey) => "Feral Monkey",
            Who::Feral(Feral::Bruiser) => "Feral Bruiser",
            Who::Feral(Feral::PackLeader) => "Pack Leader",
            Who::Kind(k) => kind_text(k).0,
        }
    }

    /// What it is good at, in about five words.
    pub fn good_at(self) -> &'static str {
        match self {
            Who::Hero(h) => match h {
                HeroId::Kelpie => "Otter. Quick, with a taser",
                HeroId::FelixNine => "Commands from a walking gun",
                HeroId::Thimble => "Old mouse, very fast needle",
                HeroId::MotherGranite => "A wall with a hammer",
                HeroId::RexSolstice => "Strikes hard from the air",
                HeroId::KingRingtail => "Blows things up, laughs",
                HeroId::TheEternal => "Heals faster than you hit",
                HeroId::Patches => "Nervous scout, sharp claws",
                HeroId::Ironjaw => "Sworn guard, strong as a door",
                HeroId::Jinx => "Thief. Leaves glitter behind her",
                HeroId::KellFisher | HeroId::RexHarmon | HeroId::Lorraine => "",
            },
            Who::Mech => "Raises whoever falls beside him",
            Who::Feral(Feral::Monkey) => "Runs in with a club",
            Who::Feral(Feral::Bruiser) => "Swings a pipe wrench",
            Who::Feral(Feral::PackLeader) => "Big, scarred. Hit and run",
            Who::Kind(k) => kind_text(k).1,
        }
    }
}

/// Every kind there is, army by army.
pub const ALL_KINDS: [UnitKind; 60] = [
    // Cat (catGPT) units: 0-9
    UnitKind::Pawdler,
    UnitKind::Nuisance,
    UnitKind::Chonk,
    UnitKind::FlyingFox,
    UnitKind::Hisser,
    UnitKind::Yowler,
    UnitKind::Mouser,
    UnitKind::Catnapper,
    UnitKind::FerretSapper,
    UnitKind::MechCommander,
    // Clawed (mice) units: 10-19
    UnitKind::Nibblet,
    UnitKind::Swarmer,
    UnitKind::Gnawer,
    UnitKind::Shrieker,
    UnitKind::Tunneler,
    UnitKind::Sparks,
    UnitKind::Quillback,
    UnitKind::Whiskerwitch,
    UnitKind::Plaguetail,
    UnitKind::WarrenMarshal,
    // Murder (corvids) units: 20-29
    UnitKind::MurderScrounger,
    UnitKind::Sentinel,
    UnitKind::Rookclaw,
    UnitKind::Magpike,
    UnitKind::Magpyre,
    UnitKind::Jaycaller,
    UnitKind::Jayflicker,
    UnitKind::Dusktalon,
    UnitKind::Hootseer,
    UnitKind::CorvusRex,
    // Seekers (badgers) units: 30-39
    UnitKind::Delver,
    UnitKind::Ironhide,
    UnitKind::Cragback,
    UnitKind::Warden,
    UnitKind::Sapjaw,
    UnitKind::Wardenmother,
    UnitKind::SeekerTunneler,
    UnitKind::Embermaw,
    UnitKind::Dustclaw,
    UnitKind::Gutripper,
    // Croak (axolotls) units: 40-49
    UnitKind::Ponderer,
    UnitKind::Regeneron,
    UnitKind::Broodmother,
    UnitKind::Gulper,
    UnitKind::Eftsaber,
    UnitKind::Croaker,
    UnitKind::Leapfrog,
    UnitKind::Shellwarden,
    UnitKind::Bogwhisper,
    UnitKind::MurkCommander,
    // LLAMA (raccoons) units: 50-59
    UnitKind::Scrounger,
    UnitKind::Bandit,
    UnitKind::HeapTitan,
    UnitKind::GlitchRat,
    UnitKind::PatchPossum,
    UnitKind::GreaseMonkey,
    UnitKind::DeadDropUnit,
    UnitKind::Wrecker,
    UnitKind::DumpsterDiver,
    UnitKind::JunkyardKing,
];

/// The file name of a kind.
pub fn unit_slug(kind: UnitKind) -> &'static str {
    match kind {
        UnitKind::Pawdler => "pawdler",
        UnitKind::Nuisance => "nuisance",
        UnitKind::Chonk => "chonk",
        UnitKind::FlyingFox => "flying_fox",
        UnitKind::Hisser => "hisser",
        UnitKind::Yowler => "yowler",
        UnitKind::Mouser => "mouser",
        UnitKind::Catnapper => "catnapper",
        UnitKind::FerretSapper => "ferret_sapper",
        UnitKind::MechCommander => "mech_commander",
        UnitKind::Nibblet => "nibblet",
        UnitKind::Swarmer => "swarmer",
        UnitKind::Gnawer => "gnawer",
        UnitKind::Shrieker => "shrieker",
        UnitKind::Tunneler => "tunneler",
        UnitKind::Sparks => "sparks",
        UnitKind::Quillback => "quillback",
        UnitKind::Whiskerwitch => "whiskerwitch",
        UnitKind::Plaguetail => "plaguetail",
        UnitKind::WarrenMarshal => "warren_marshal",
        // Murder (corvids)
        UnitKind::MurderScrounger => "murder_scrounger",
        UnitKind::Sentinel => "sentinel",
        UnitKind::Rookclaw => "rookclaw",
        UnitKind::Magpike => "magpike",
        UnitKind::Magpyre => "magpyre",
        UnitKind::Jaycaller => "jaycaller",
        UnitKind::Jayflicker => "jayflicker",
        UnitKind::Dusktalon => "dusktalon",
        UnitKind::Hootseer => "hootseer",
        UnitKind::CorvusRex => "corvus_rex",
        // Seekers (badgers)
        UnitKind::Delver => "delver",
        UnitKind::Ironhide => "ironhide",
        UnitKind::Cragback => "cragback",
        UnitKind::Warden => "warden",
        UnitKind::Sapjaw => "sapjaw",
        UnitKind::Wardenmother => "wardenmother",
        UnitKind::SeekerTunneler => "seeker_tunneler",
        UnitKind::Embermaw => "embermaw",
        UnitKind::Dustclaw => "dustclaw",
        UnitKind::Gutripper => "gutripper",
        // Croak (axolotls)
        UnitKind::Ponderer => "ponderer",
        UnitKind::Regeneron => "regeneron",
        UnitKind::Broodmother => "broodmother",
        UnitKind::Gulper => "gulper",
        UnitKind::Eftsaber => "eftsaber",
        UnitKind::Croaker => "croaker",
        UnitKind::Leapfrog => "leapfrog",
        UnitKind::Shellwarden => "shellwarden",
        UnitKind::Bogwhisper => "bogwhisper",
        UnitKind::MurkCommander => "murk_commander",
        // LLAMA (raccoons)
        UnitKind::Scrounger => "scrounger",
        UnitKind::Bandit => "bandit",
        UnitKind::HeapTitan => "heap_titan",
        UnitKind::GlitchRat => "glitch_rat",
        UnitKind::PatchPossum => "patch_possum",
        UnitKind::GreaseMonkey => "grease_monkey",
        UnitKind::DeadDropUnit => "dead_drop_unit",
        UnitKind::Wrecker => "wrecker",
        UnitKind::DumpsterDiver => "dumpster_diver",
        UnitKind::JunkyardKing => "junkyard_king",
    }
}

/// Sizes by role: workers and swarms small, tanks and leaders large.
fn kind_size(kind: UnitKind) -> f32 {
    use UnitKind::*;
    match kind {
        Nibblet | Swarmer | GlitchRat => 28.0,
        Pawdler | MurderScrounger | Delver | Ponderer | Scrounger => 32.0,
        Nuisance | Mouser | Gnawer | Sparks | Bandit | DeadDropUnit | Magpike | Dustclaw => 32.0,
        Regeneron | Sentinel | Tunneler | SeekerTunneler | Leapfrog | Eftsaber => 34.0,
        Hisser | FerretSapper | Shrieker | Rookclaw | Magpyre | Jaycaller | Jayflicker => 35.0,
        Warden | Sapjaw | Croaker | PatchPossum | GreaseMonkey | FlyingFox => 36.0,
        Yowler | Whiskerwitch | Plaguetail | Dusktalon | Bogwhisper | Broodmother => 37.0,
        Wrecker | DumpsterDiver | Embermaw | Hootseer | Gutripper => 39.0,
        Catnapper | Chonk | Quillback | Ironhide | Gulper | Shellwarden => 45.0,
        Cragback | HeapTitan => 48.0,
        MechCommander | WarrenMarshal | CorvusRex | Wardenmother | MurkCommander
        | JunkyardKing => 54.0,
    }
}

/// Name and five words per kind.
fn kind_text(kind: UnitKind) -> (&'static str, &'static str) {
    use UnitKind::*;
    match kind {
        Pawdler => ("Pawdler", "Gathers food and builds"),
        Nuisance => ("Nuisance", "Quick, cheap, gets everywhere"),
        Chonk => ("Chonk", "Takes the blows for others"),
        FlyingFox => ("Flying Fox", "Fast bat, flies over everything"),
        Hisser => ("Hisser", "Spits from afar, fragile"),
        Yowler => ("Yowler", "Louder friends hit harder"),
        Mouser => ("Mouser", "Silent scout, sees far"),
        Catnapper => ("Catnapper", "Slow gun against buildings"),
        FerretSapper => ("Ferret Sapper", "Carries bombs to buildings"),
        MechCommander => ("Mech Commander", "Huge gun, leads the army"),
        Nibblet => ("Nibblet", "Gathers food and builds"),
        Swarmer => ("Swarmer", "Weak alone, never alone"),
        Gnawer => ("Gnawer", "Chews through buildings"),
        Shrieker => ("Shrieker", "Screams from a distance"),
        Tunneler => ("Tunneler", "Digs ways under the map"),
        Sparks => ("Sparks", "Runs, then shocks"),
        Quillback => ("Quillback", "A slow wall of spines"),
        Whiskerwitch => ("Whiskerwitch", "Hexes foes, helps friends"),
        Plaguetail => ("Plaguetail", "Poison cloud, worse when dead"),
        WarrenMarshal => ("Warren Marshal", "Makes the whole swarm braver"),
        MurderScrounger => ("Scrounger Crow", "Gathers food and builds"),
        Sentinel => ("Sentinel", "Very long shot, fragile"),
        Rookclaw => ("Rookclaw", "Dives in, hits hard"),
        Magpike => ("Magpike", "Steals what you gathered"),
        Magpyre => ("Magpyre", "Jams signals, plants decoys"),
        Jaycaller => ("Jaycaller", "Its call speeds up friends"),
        Jayflicker => ("Jayflicker", "Which one is real?"),
        Dusktalon => ("Dusktalon", "Strikes from the dark"),
        Hootseer => ("Hootseer", "Sees all, spreads dread"),
        CorvusRex => ("Corvus Rex", "Sees all, leads the crows"),
        Delver => ("Delver", "Gathers food and builds"),
        Ironhide => ("Ironhide", "Shield up, hard to move"),
        Cragback => ("Cragback", "Throws rocks very far"),
        Warden => ("Warden", "Guards its ground, long reach"),
        Sapjaw => ("Sapjaw", "Bites through armor"),
        Wardenmother => ("Wardenmother", "A fortress that walks"),
        SeekerTunneler => ("Deep Tunneler", "Digs ways under the map"),
        Embermaw => ("Embermaw", "Burns the ground from afar"),
        Dustclaw => ("Dustclaw", "Ambushes out of the dust"),
        Gutripper => ("Gutripper", "Angrier with every kill"),
        Ponderer => ("Ponderer", "Gathers in water, slowly"),
        Regeneron => ("Regeneron", "Grows back what it loses"),
        Broodmother => ("Broodmother", "Heals friends, has many children"),
        Gulper => ("Gulper", "Swallows the wounded whole"),
        Eftsaber => ("Eftsaber", "Poison blade from the water"),
        Croaker => ("Croaker", "Lobs bog from far away"),
        Leapfrog => ("Leapfrog", "Hops in, hops out"),
        Shellwarden => ("Shellwarden", "Shuts its shell and waits"),
        Bogwhisper => ("Bogwhisper", "Curses, and sometimes prophecies"),
        MurkCommander => ("Murk Commander", "Leads from the deep end"),
        Scrounger => ("Scrounger", "Gathers scrap and builds"),
        Bandit => ("Bandit", "Quick, with sticky fingers"),
        HeapTitan => ("Heap Titan", "Wears a whole scrapyard"),
        GlitchRat => ("Glitch Rat", "Chews cables, breaks machines"),
        PatchPossum => ("Patch Possum", "Heals with duct tape"),
        GreaseMonkey => ("Grease Monkey", "Shoots junk from afar"),
        DeadDropUnit => ("Dead Drop", "Listens from the trash"),
        Wrecker => ("Wrecker", "Takes buildings apart"),
        DumpsterDiver => ("Dumpster Diver", "Throws trash, hides in it"),
        JunkyardKing => ("Junkyard King", "Rules from a rolling throne"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The panel gives the line one row: five words, no more than fits.
    #[test]
    fn what_a_unit_is_good_at_fits_its_row() {
        for kind in ALL_KINDS {
            let text = Who::Kind(kind).good_at();
            assert!(text.split(' ').count() <= 5, "{text}");
            assert!(text.len() <= 33, "{text}");
        }
    }

    #[test]
    fn a_look_changes_name_and_picture() {
        let who = Who::new(UnitKind::Chonk, None, Some(&Look::PackLeader));
        assert_eq!(who.name(), "Pack Leader");
        assert!(who.is_leader());
        let who = Who::new(UnitKind::Chonk, None, Some(&Look::As(UnitKind::Ironhide)));
        assert_eq!(who, Who::Kind(UnitKind::Ironhide));
    }
}
