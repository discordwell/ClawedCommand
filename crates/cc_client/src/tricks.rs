//! What a button of a unit or an upgrade does, in a few words.

use cc_core::abilities::AbilityId;
use cc_core::components::UpgradeType;
use cc_sim::systems::research_system::{UpgradeCategory, upgrade_category};

/// What an ability does when its button is pressed. `None`: it is always on and has no button.
pub fn what_it_does(ability: AbilityId) -> Option<&'static str> {
    use AbilityId::*;
    Some(match ability {
        // Cats
        SpiteCarry => "Gathers faster for five seconds",
        Revulsion => "Pushes foes away",
        Hairball => "Fur wall. Nobody gets past",
        Zoomies => "Too fast to hurt, or to fight",
        LoafMode => "Sits down, feels half of it",
        EcholocationPulse => "Hears who hides nearby",
        FruitDrop => "A melon from high above",
        Disoriented => "Foes nearby walk at half speed",
        DisgustMortar => "Hurts every foe close by",
        HarmonicResonance => "Sings: friends nearby hit harder",
        DissonantScreech => "Foes nearby walk at half speed",
        Lullaby => "Sings: foes nearby get slower",
        Tag => "Everybody hits that one harder",
        ContagiousYawning => "Foes nearby fall asleep",
        SiegeNap => "Lies down and shoots farther",
        ShapedCharge => "A bomb. Houses hate it",
        BoobyTrap => "A bomb waits underground",
        TacticalUplink => "Friends nearby recover sooner",
        Override => "Their fighter is ours now",
        // Mice
        PileOn => "Hits harder for a moment",
        Scatter => "Runs faster for a moment",
        ChewThrough => "Keeps biting, and harder",
        SonicSpit => "Stuns foes nearby",
        SonicBarrage => "Blows a whole row back",
        EcholocationPing => "Hears who hides nearby",
        BurrowExpress => "Runs faster for a moment",
        BurrowUndermine => "Foes nearby cannot move",
        ShortCircuit => "No tricks for foes nearby",
        DaisyChain => "Stuns foes nearby",
        SpineWall => "Spines up: less gets through",
        QuillBurst => "Hurts every foe close by",
        StubbornAdvance => "Harder to hurt, and hits harder",
        HexOfMultiplication => "Foes nearby walk at half speed",
        DatacromanticRitual => "No tricks for foes nearby",
        MiasmaTrail => "Stinks, and hits harder",
        ExpendableHeroism => "Foes nearby stand and stare",
        WhiskernetRelay => "Hits harder for ten seconds",
        // Badgers
        SubterraneanHaul => "Runs faster for a while",
        EmergencyBurrow => "Digs in: less gets through",
        ShieldWall => "Shield up: less gets through",
        GrudgeCharge => "Runs in and hits harder",
        Entrench => "Digs in: stays, hits harder",
        SeismicSlam => "Stuns foes nearby",
        Intercept => "Faster, and harder to hurt",
        RallyCry => "Foes nearby walk at half speed",
        Lockjaw => "Holds on to who it bites",
        FortressProtocol => "Harder to hurt for a while",
        CalculatedCounterstrike => "Hits harder for a while",
        DeepBore => "Hurts foes beside it",
        Undermine => "Foes nearby cannot move",
        ScorchedEarth => "Burns every foe close by",
        DustCloud => "Foes nearby walk at half speed",
        SentryBurrow => "Digs in: less gets through",
        RecklessLunge => "Runs in and hits harder",
        // Crows
        Scavenge => "Gathers faster for a moment",
        MimicCall => "Foes nearby walk at half speed",
        Overwatch => "Watches: less gets through",
        TalonDive => "Hurts every foe close by",
        Pilfer => "Runs faster for a moment",
        GlitterBomb => "Glitter: foes at half speed",
        SignalJam => "No tricks for foes, far around",
        DecoyNest => "Foes nearby look the wrong way",
        Rewire => "No tricks for foes nearby",
        MurderRallyCry => "Foes nearby slower and weaker",
        Cacophony => "Stuns foes nearby",
        PhantomFlock => "Foes nearby look the wrong way",
        MirrorPosition => "Runs faster for a moment",
        SilentStrike => "One hard stab, close by",
        DeathOmen => "Bad news for who stands close",
        AllSeeingLie => "Shows what hides",
        // Raccoons
        PlayDead => "Lies there. Nothing hurts it",
        JuryRig => "Mended: less gets through",
        Getaway => "Runs faster for a moment",
        WreckBall => "Hurts every foe close by",
        MagneticPulse => "Pulls foes nearer",
        CableGnaw => "No tricks for who is beside it",
        SignalScramble => "No tricks for foes, far around",
        DuctTapeFix => "Taped: less gets through",
        SalvageResurrection => "Stuns who stands beside it",
        SalvageTurret => "Hurts foes beside it",
        JunkMortarMode => "Sits down, shoots twice as far",
        TrashHeapAmbush => "Jumps out: fast, hits harder",
        LeakInjection => "Hits harder for a while",
        PryBar => "Stuns who stands beside it",
        ChainBreak => "Hurts all close by, houses most",
        RefuseShield => "Bin lid up: less gets through",
        StenchCloudAbility => "Foes nearby walk at half speed",
        FrankensteinProtocol => "Hurts every foe close by",
        OverclockCascade => "Faster, and hits harder",
        // Frogs
        LimbToss => "Throws an arm. It has more",
        RegrowthBurst => "Grows back: less gets through",
        Transfusion => "Foes nearby get wet and slow",
        PrimordialSoup => "Harder to hurt, and hits harder",
        Devour => "Holds who stands beside it",
        Regurgitate => "Hurts every foe close by",
        Waterway => "Swims off, faster",
        Venomstrike => "A bite that makes foes slow",
        Inflate => "Puffs up and shoots farther",
        Hop => "Faster for a moment",
        TongueLash => "Its tongue holds foes nearby",
        HunkerAbility => "Shell shut, feels half of it",
        TidalMemory => "Harder to hurt for a while",
        MireCurse => "Foes nearby get wet and slow",
        Prophecy => "Shows what hides",
        GrokProtocol => "Faster, and hits harder",
        _ => return None,
    })
}

/// What an upgrade changes, for everybody and for good.
pub fn what_it_brings(upgrade: UpgradeType) -> &'static str {
    match (upgrade_category(upgrade), upgrade) {
        (UpgradeCategory::Damage, _) => "All fighters hit harder",
        (UpgradeCategory::Health, _) => "All fighters last longer",
        (UpgradeCategory::Speed, _) => "Everybody runs faster",
        (UpgradeCategory::Gate, UpgradeType::SiegeTraining) => "For Catnappers, the big guns",
        (UpgradeCategory::Gate, UpgradeType::MechPrototype) => "For the Mech Commander",
        (UpgradeCategory::Gate, _) => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::who::ALL_KINDS;
    use cc_core::abilities::{AbilityActivation, ability_def, unit_abilities};

    /// The panel has one row for it, and whatever can be pressed has a line.
    #[test]
    fn what_a_button_does_fits_its_row() {
        for ability in ALL_KINDS.into_iter().flat_map(unit_abilities) {
            let line = what_it_does(*ability);
            assert!(line.is_none_or(|l| l.len() <= 33), "{ability:?}: {line:?}");
            let pressed = ability_def(*ability).activation != AbilityActivation::Passive;
            assert_eq!(pressed, line.is_some(), "{ability:?}");
        }
    }
}
