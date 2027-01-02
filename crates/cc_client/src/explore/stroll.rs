//! Two people who walk and talk ([`cc_core::stroll`]): here they get their
//! places on the map, their lines in the box, and the view that goes with them.

use bevy::prelude::*;
use bevy::time::Fixed as Steps;

use cc_core::components::{MoveTarget, Path, Position};
use cc_core::coords::WorldPos;
use cc_core::math::Fixed;
use cc_core::stroll::{Spot, Stroll};

use super::{ExploreNpc, ExploreState, iso_on};
use crate::renderer::figures::Figure;
use crate::renderer::units::{Facing, Stood};
use crate::ui::dialogue::{DialogueState, time_of};
use cc_sim::campaign::state::CampaignState;
use cc_sim::resources::MapResource;

/// Seconds of a step of the simulation.
const STEP_SECS: f32 = 0.1;
/// People look at the two from so many tiles away.
const NOTICED: f32 = 5.5;
/// The view is so many tiles ahead of them.
const AHEAD: f32 = 1.2;
/// And so many map pixels above them.
const OVER_THE_BOX: f32 = 30.0;

/// The walk that is on.
pub struct Together {
    pub stroll: Stroll,
    /// The one beside the hero, by id, until he goes his own way.
    pub with: Option<String>,
    /// The one who has gone his own way, and where he is now.
    gone: Option<(String, Vec2)>,
    /// How close the view is meanwhile.
    pub zoom: Option<f32>,
    /// A picture of it has been drawn.
    seen: bool,
    /// Seconds since the line on show began.
    since: f32,
}

impl Together {
    pub fn new(stroll: Stroll, with: String, zoom: Option<f32>) -> Self {
        Self { stroll, with: Some(with), gone: None, zoom, seen: false, since: 0.0 }
    }

    /// He leaves the hero and goes where he has been sent.
    pub fn part(&mut self, npc: &str) {
        if self.with.as_deref() == Some(npc) {
            self.gone = self.with.take().map(|id| (id, Vec2::from(self.stroll.other_at().0)));
        }
    }

    /// Between the two, a little ahead: where the view looks. Who leaves stays in
    /// it as long as the last words last.
    pub fn middle(&self) -> Spot {
        let ((a, way), (b, _)) = (self.stroll.hero_at(), self.stroll.other_at());
        let b = self.gone.as_ref().map_or(b, |(_, at)| [at.x, at.y]);
        let ahead = AHEAD * self.stroll.hero.speed.min(1.0);
        [(a[0] + b[0]) / 2.0 + way[0] * ahead, (a[1] + b[1]) / 2.0 + way[1] * ahead]
    }

    /// The view is somewhere else when the walk begins: it does not travel there.
    pub fn first_seen(&mut self) -> bool {
        !std::mem::replace(&mut self.seen, true)
    }
}

fn world(at: Vec2) -> WorldPos {
    WorldPos { x: Fixed::from_num(at.x), y: Fixed::from_num(at.y) }
}

/// Between the line that is on show and the places of the two: the next step,
/// and where they look.
pub fn walk_together(
    time: Res<Time>,
    steps: Res<Time<Steps>>,
    mut commands: Commands,
    mut state: ResMut<ExploreState>,
    dialogue: Res<DialogueState>,
    mut heroes: Query<(&mut Position, &mut Stood, &mut Facing)>,
    mut npcs: Query<(Entity, &mut ExploreNpc)>,
    mut figures: Query<&mut Figure>,
    mut was_on: Local<bool>,
) {
    let state = &mut *state;
    let Some(walk) = state.together.as_mut() else {
        if std::mem::take(&mut *was_on) {
            figures.iter_mut().for_each(|mut f| (f.moment.talk, f.aside) = (0.0, false));
        }
        return;
    };
    *was_on = true;
    walk.since += time.delta_secs();
    match dialogue.number() {
        Some(line) if line != walk.stroll.now() => {
            walk.stroll.say(line);
            walk.since = 0.0;
        }
        Some(_) => {}
        None => walk.stroll.all_said(),
    }
    walk.stroll.step(time.delta_secs().min(0.1));

    // Who speaks nods and looks over at the other for a while; who listens looks
    // over towards the end.
    let name = |id: &str| state.runtime.as_ref()?.scene().npcs.iter().find(|n| n.id == id).map(|n| n.name.clone());
    let told = dialogue.line().map(|line| {
        let part = walk.since / time_of(line);
        (walk.with.as_deref().and_then(name).as_ref() == Some(&line.speaker), part)
    });
    let mut act = |entity: Entity, other: bool| {
        let Ok(mut figure) = figures.get_mut(entity) else { return };
        let speaks = told.is_some_and(|(other_speaks, part)| other_speaks == other && part < 0.75);
        figure.aside = told.is_some_and(|(_, part)| if speaks { (0.08..0.6).contains(&part) } else { (0.55..0.9).contains(&part) });
        let talk = &mut figure.moment.talk;
        *talk += (if speaks { 1.0 } else { 0.0 } - *talk) * (time.delta_secs() * 7.0).min(1.0);
    };
    if let Some(hero) = state.hero {
        act(hero, false);
    }
    let (hero, other) = (walk.stroll.hero_at(), walk.stroll.other_at());
    let [(hero, hero_way), (other, other_way)] = [hero, other].map(|(at, way)| (Vec2::from(at), Vec2::from(way)));
    // On the screen they look at each other, though one is a little farther up.
    let across = |from: Vec2, to: Vec2| {
        let side = (to.x - from.x) - (to.y - from.y);
        Vec2::new(1.0, -1.0) * if side < 0.0 { -1.0 } else { 1.0 }
    };
    let stands = |speed: f32| speed < 0.1;
    if let Some(entity) = state.hero
        && let Ok((mut pos, mut stood, mut facing)) = heroes.get_mut(entity)
    {
        // Drawn on the way from where it stood to where it is: exactly here now.
        let (part, step) = (steps.overstep_fraction(), hero_way * walk.stroll.hero.speed * STEP_SECS);
        stood.0 = world(hero - step * part);
        pos.world = world(hero + step * (1.0 - part));
        commands.entity(entity).remove::<(MoveTarget, Path)>();
        facing.look(match walk.stroll.look() {
            _ if !stands(walk.stroll.hero.speed) => hero_way,
            Some(at) => Vec2::from(at) - hero,
            None => across(hero, other),
        });
    }
    for (entity, mut npc) in npcs.iter_mut() {
        if walk.with.as_ref() == Some(&npc.id) {
            act(entity, true);
        }
        if walk.with.as_ref() == Some(&npc.id) {
            npc.led(other);
            npc.looks = Some(if stands(walk.stroll.other.speed) { across(other, hero) } else { other_way });
        } else {
            // Whoever they pass looks up.
            let near = hero.distance(npc.pos) < NOTICED;
            npc.looks = near.then(|| across(npc.pos, hero));
            if let Some((_, at)) = walk.gone.as_mut().filter(|(id, _)| *id == npc.id) {
                (*at, npc.looks) = (npc.pos, None);
            }
        }
    }
}

/// Esc: enough of it. Both are where the way ends.
pub fn skip_walk(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut state: ResMut<ExploreState>,
    mut dialogue: ResMut<DialogueState>,
    mode: Option<Res<crate::input::InputMode>>,
) {
    let typing = mode.is_some_and(|m| *m == crate::input::InputMode::Prompt);
    let Some(walk) = state.together.as_mut().filter(|_| !typing) else {
        return;
    };
    if keys.just_pressed(KeyCode::Escape) {
        keys.clear_just_pressed(KeyCode::Escape);
        walk.stroll.finish();
        walk.seen = false;
        dialogue.active = false;
    }
}

/// Where the view looks while the two walk, how close it is (`None`: as always in
/// this scene), and whether it is there at once.
pub fn view(state: &mut ExploreState, map: &MapResource) -> Option<(Vec2, Option<f32>, bool)> {
    let walk = state.together.as_mut()?;
    // The box covers the foot of the window.
    let at = iso_on(&map.map, world(Vec2::from(walk.middle()))) + Vec2::Y * OVER_THE_BOX;
    Some((at, walk.zoom.filter(|_| walk.gone.is_none()), walk.first_seen()))
}

/// A name over somebody's head.
#[derive(Component)]
pub struct NameTag;

/// While somebody talks nobody's name covers them: who speaks stands in the
/// box. And a name promises an answer: none while only the work can be used.
pub fn hide_names(state: Res<ExploreState>, talk: Res<DialogueState>, campaign: Res<CampaignState>, mut tags: Query<&mut Visibility, With<NameTag>>) {
    let shown = if state.together.is_some() || talk.active || state.runtime.as_ref().is_some_and(|r| r.only_few(&*campaign)) { Visibility::Hidden } else { Visibility::Inherited };
    for mut tag in tags.iter_mut() {
        tag.set_if_neq(shown);
    }
}

#[cfg(test)]
mod tests {
    use super::super::Ground;
    use super::*;
    use cc_core::coords::GridPos;
    use cc_core::explore::{ExploreRuntime, ExploreScene, MemoryStore, ScriptStore, inline_map};
    use cc_core::mission::{DialogueLine, MissionDefinition, TriggerAction};

    /// The office, its opening walk, and the lines that are said on it.
    fn office() -> (ExploreScene, MissionDefinition, Stroll, Vec<DialogueLine>) {
        let read = |path: &str| {
            let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/campaign");
            std::fs::read_to_string(assets.join(path)).unwrap()
        };
        let scene: ExploreScene = ron::from_str(&read("scenes/dream_office.ron")).unwrap();
        let mission: MissionDefinition = ron::from_str(&read("dream_office.ron")).unwrap();
        let steps = &scene.cutscenes.iter().find(|c| c.id == "opening").unwrap().steps;
        let Some(TriggerAction::WalkTogether { side, from, way, .. }) = steps.first() else {
            panic!("the opening is a walk");
        };
        let lines: Vec<_> = way.iter().map(|s| mission.dialogue[s.says].clone()).collect();
        let stroll = Stroll::new(*from, *side, way.clone(), lines.iter().map(time_of).collect());
        (scene, mission, stroll, lines)
    }

    /// Goes through the walk as the page does, sixty pictures a second. A line is
    /// pressed away after `patience` seconds. Returns how long each line stood and
    /// where the hero was at its end, and the seconds of it all.
    fn play(mut stroll: Stroll, lines: &[DialogueLine], patience: f32) -> (Vec<(f32, Spot)>, f32) {
        let mut box_ = DialogueState::default();
        box_.push_lines(lines);
        let (mut stood, mut since, mut all) = (Vec::new(), 0.0, 0.0);
        const DT: f32 = 1.0 / 60.0;
        while !(box_.number().is_none() && stroll.is_there()) {
            let before = box_.number();
            if since > patience {
                box_.go_on();
            }
            box_.pass_time(DT, stroll.may_go_on());
            if box_.number() != before {
                stood.push((since, stroll.hero_at().0));
                since = 0.0;
                match box_.number() {
                    Some(line) => stroll.say(line),
                    None => stroll.all_said(),
                }
            }
            stroll.step(DT);
            (since, all) = (since + DT, all + DT);
            assert!(all < 120.0, "the walk hangs at line {:?}", box_.number());
        }
        (stood, all)
    }

    #[test]
    fn kell_and_rex_say_all_twelve_lines_on_their_way_to_the_desk() {
        let (scene, _, stroll, lines) = office();
        let said: Vec<usize> = match &scene.cutscenes.iter().find(|c| c.id == "opening").unwrap().steps[0] {
            TriggerAction::WalkTogether { way, .. } => way.iter().map(|s| s.says).collect(),
            _ => unreachable!(),
        };
        assert_eq!(said, (0..12).collect::<Vec<_>>(), "every line, in its order");
        let (stood, all) = play(stroll, &lines, f32::MAX);
        for ((stood, _), line) in stood.iter().zip(&lines) {
            assert!(*stood > time_of(line) - 0.1, "cut after {stood} s: {}", line.text);
            assert!(*stood < time_of(line) + 2.5, "hangs for {stood} s: {}", line.text);
        }
        assert!((50.0..75.0).contains(&all), "{all} s from the big screens to the desk");
        let (before, after) = (stood[5].1, stood[6].1);
        assert!(length(before, after) < 0.03, "both stand at \"Jesus, Kell.\": {before:?} {after:?}");
        let desk = stood[11].1;
        assert!(length(desk, [57.0, 28.0]) < 0.1, "Kell is at his desk: {desk:?}");
    }

    #[test]
    fn who_presses_on_brings_them_to_the_desk_sooner() {
        let (_, _, stroll, lines) = office();
        let (_, slow) = play(stroll.clone(), &lines, f32::MAX);
        let (_, quick) = play(stroll.clone(), &lines, 1.0);
        assert!(quick < 0.6 * slow, "{quick} s against {slow} s");
        let mut skipped = stroll;
        skipped.finish();
        assert!(length(skipped.hero_at().0, [57.0, 28.0]) < 0.1);
    }

    #[test]
    fn nothing_stands_in_their_way() {
        let (scene, mission, stroll, _) = office();
        let runtime = ExploreRuntime::new(scene.clone());
        let mut store = MemoryStore::default();
        store.set_flag("first_pass", true);
        let ground = Ground::new(&inline_map(&mission).unwrap(), &scene, Ground::now(&runtime, &store));
        let chair = GridPos::new(57, 28);
        let blocked: Vec<_> = stroll.tiles().into_iter().filter(|t| *t != chair && !ground.floor.is_passable(*t)).collect();
        assert!(blocked.is_empty(), "they walk through furniture at {blocked:?}");
    }

    fn length(a: Spot, b: Spot) -> f32 {
        Vec2::from(a).distance(Vec2::from(b))
    }
}
