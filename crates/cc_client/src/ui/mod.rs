pub mod act_title_card;
pub mod air_line;
pub mod briefing;
pub mod build_menu;
pub mod campaign_menu;
pub mod campaign_save;
pub mod chatter;
pub mod cinematic;
pub mod command_line;
pub mod debrief;
pub mod dialogue;
pub mod everybody;
pub mod finger_tip;
pub mod goals;
pub mod kit;
pub mod notifications;
pub mod pause_menu;
pub mod portraits;
pub mod questions;
pub mod resource_bar;
pub mod shout;
pub mod stage;
pub mod talk_log;
pub mod under_attack;
pub mod unit_panel;
pub mod voices;
pub mod world_map;

// Agent-dependent UI modules — need cc_agent crate
#[cfg(any(feature = "native", feature = "wasm-agent"))]
pub mod agent_chat;
#[cfg(any(feature = "native", feature = "wasm-agent"))]
pub mod construct_mode;
#[cfg(any(feature = "native", feature = "wasm-agent"))]
pub mod lieutenants;
#[cfg(any(feature = "native", feature = "wasm-agent"))]
pub mod plan_line;
#[cfg(any(feature = "native", feature = "wasm-agent"))]
pub mod prompt_overlay;
pub mod voice_hud;

use bevy::prelude::*;

use cc_sim::campaign::state::{CampaignPhase, CampaignState};

/// Identifies which player the local client controls.
#[derive(Resource, Default)]
pub struct LocalPlayer(pub u8);

/// Shared UI state -- notifications, etc.
#[derive(Resource, Default)]
pub struct UiState {
    /// Active toast notifications: (message, remaining_seconds).
    pub notifications: Vec<(String, f32)>,
}

pub struct UiPlugin;

impl Plugin for UiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LocalPlayer>()
            .init_resource::<UiState>()
            .init_resource::<under_attack::Losses>()
            .init_resource::<crate::yard_view::LookAt>()
            .init_resource::<dialogue::DialogueState>()
            .init_resource::<portraits::PortraitHandles>()
            .init_resource::<goals::GoalLine>()
            .init_resource::<goals::Commanded>()
            .init_resource::<stage::InScene>()
            .init_resource::<stage::Stage>()
            .init_resource::<talk_log::LogPage>()
            .init_resource::<kit::Fit>()
            .init_resource::<goals::Head>()
            .init_resource::<cc_sim::campaign::state::Talk>()
            .init_resource::<campaign_menu::AvailableMissions>()
            .init_resource::<pause_menu::PauseMenuOpen>()
            .init_resource::<debrief::DebriefState>()
            .init_resource::<act_title_card::ActTitleTimer>()
            .init_resource::<briefing::BriefingState>()
            .init_resource::<campaign_save::SaveWatch>()
            .add_systems(
                Startup,
                (
                    resource_bar::spawn_resource_bar,
                    build_menu::spawn_placement_hint,
                    unit_panel::spawn_unit_panel,
                    notifications::spawn_notifications,
                    dialogue::spawn_dialogue,
                    goals::spawn_goals,
                    (everybody::spawn_everybody, under_attack::spawn_notice, finger_tip::spawn_tip, stage::spawn_bars, questions::spawn_column, air_line::spawn_air_line, talk_log::spawn_log),
                    briefing::spawn_briefing,
                    campaign_menu::spawn_campaign_menu,
                    debrief::spawn_debrief,
                    act_title_card::spawn_act_title_card,
                    world_map::spawn_world_map,
                    pause_menu::spawn_pause_menu,
                    campaign_save::load_campaign_save,
                ),
            )
            .add_systems(PreUpdate, load_campaign_missions)
            .add_systems(
                Update,
                (
                    resource_bar::update_resource_bar,
                    resource_bar::picture_the_food,
                    build_menu::update_placement_hint,
                    unit_panel::update_unit_panel,
                    (unit_panel::update_order_buttons, unit_panel::point_beside),
                    notifications::update_notifications,
                    briefing::update_briefing,
                    briefing::briefing_input_system,
                    campaign_menu::update_campaign_menu,
                ),
            )
            .add_systems(
                Update,
                (
                    debrief::dream_debrief_auto_skip,
                    debrief::update_debrief
                        .after(debrief::dream_debrief_auto_skip),
                    debrief::debrief_interaction.after(debrief::update_debrief),
                    act_title_card::update_act_title_card,
                    act_title_card::act_title_input.after(act_title_card::update_act_title_card),
                    world_map::update_world_map,
                    world_map::world_map_interaction,
                    world_map::world_map_input,
                    campaign_save::auto_save_campaign.after(debrief::update_debrief),
                ),
            );
        app.add_systems(
            Update,
            (
                (kit::fit_window, kit::fit_new, unit_panel::fold_unit_panel, goals::place_goal, campaign_menu::fold_title).chain(),
                (finger_tip::tell_of_two_fingers, crate::mission_view::name_places).after(goals::update_goals),
                (kit::shade_buttons, kit::scroll),
                (stage::hear_scenes, stage::play_scenes, stage::step_up, stage::tell_the_simulation, dialogue::draw_dialogue)
                    .chain()
                    .after(dialogue::update_dialogue),
                questions::show_questions,
                air_line::draw_air_line,
                portraits::fetch_cast,
                (stage::draw_bars, everybody::show_everybody, everybody::place_corner).chain(),
                voices::babble,
                goals::update_goals,
                goals::show_title.after(goals::update_goals),
                goals::point_the_arrow
                    .after(goals::update_goals)
                    .after(crate::renderer::camera::camera_system),
                goals::hide_idle_resource_bar,
                crate::mission_view::update_sight_discs,
                (
                    crate::contact_view::draw_contacts,
                    crate::contact_view::show_faded_contacts,
                    crate::contact_view::draw_states,
                    crate::front_view::draw_gathering,
                    crate::stage_view::draw_glitter,
                    crate::stage_view::show_glitter_gone,
                    crate::stage_view::draw_dazed,
                    crate::stage_view::draw_rewired,
                    crate::stage_view::draw_loads,
                    crate::stage_view::light_the_stage,
                ),
                (
                    crate::yard_view::draw_voices,
                    crate::yard_view::show_blasts,
                    crate::yard_view::draw_lost_yards,
                    crate::yard_view::draw_charges,
                    crate::yard_view::tell_of_losses,
                    crate::yard_view::look_at_the_site.after(goals::point_the_arrow),
                    (crate::help_view::greet_helpers, crate::help_view::draw_helpers),
                ),
                (
                    crate::water_view::draw_waterlines,
                    crate::water_view::sink_figures,
                    crate::water_view::draw_floods,
                    crate::lever_view::draw_wheels,
                    crate::lever_view::size_wheel_stands,
                    crate::lever_view::draw_stations,
                ),
                (crate::mission_view::place_scenery, crate::mission_view::hold_the_rod).chain(),
                (
                    crate::mission_view::ring_there,
                    crate::mission_view::look_there,
                    crate::mission_view::come_along.run_if(not(crate::watch::follows)),
                )
                    .chain()
                    .after(crate::renderer::camera::camera_system),
            ),
        );
        app.add_systems(
            PreUpdate,
            stage::skip_scenes.after(command_line::take_keys).before(pause_menu::pause_menu_toggle),
        );
        chatter::register(app);
        pause_menu::register_pause_systems(app);
        app.add_systems(Update, (talk_log::keep_talk, talk_log::open_log, talk_log::show_log).chain().after(pause_menu::update_pause_menu));
        add_hud_input_systems(app);

        // Agent-dependent UI systems
        #[cfg(any(feature = "native", feature = "wasm-agent"))]
        {
            app.init_resource::<prompt_overlay::ScriptManagerExpanded>()
                .add_systems(
                    Startup,
                    (
                        agent_chat::spawn_agent_chat,
                        construct_mode::spawn_construct_mode,
                        prompt_overlay::spawn_prompt_overlay,
                        (plan_line::spawn_plan_line, lieutenants::spawn_panel),
                    ),
                )
                .init_resource::<cc_agent::commander::session::CommanderLink>()
                .init_resource::<lieutenants::Works>()
                .init_resource::<lieutenants::Folded>()
                .init_resource::<lieutenants::own::OwnLieutenants>()
                .add_systems(Update, plan_line::draw_plan_line.after(goals::place_goal))
                .add_systems(
                    Update,
                    (
                        lieutenants::press_panel,
                        #[cfg(target_arch = "wasm32")]
                        lieutenants::keep_texts,
                        lieutenants::watch_them_work.after(crate::orders_given::look_at_orders),
                        lieutenants::lay_out_panel.after(goals::place_goal),
                        lieutenants::draw_rows,
                    )
                        .chain(),
                )
                .add_systems(
                    Update,
                    (
                        agent_chat::update_agent_chat,
                        (
                            agent_chat::agent_quick_commands,
                            construct_mode::construct_mode_toggle,
                            construct_mode::construct_mode_keys,
                        )
                            .in_set(pause_menu::GameHotkeys),
                        construct_mode::update_construct_mode,
                        prompt_overlay::prompt_overlay_visibility,
                        prompt_overlay::prompt_text_input,
                        prompt_overlay::update_prompt_display,
                        prompt_overlay::update_undo_toast,
                    ),
                );
        }
    }
}

/// HUD systems that read keys and clicks as game orders; the pause menu
/// holds them while it is open (see [`pause_menu::GameHotkeys`]).
pub fn add_hud_input_systems(app: &mut App) {
    app.init_resource::<unit_panel::ShownKinds>().add_systems(
        Update,
        (
            unit_panel::click_unit_panel.after(crate::input::orders::update_order_card),
            dialogue::update_dialogue,
            questions::take_answers,
            everybody::pick_everybody.run_if(any_with_component::<everybody::EverybodyButton>),
        )
            .in_set(pause_menu::GameHotkeys),
    );
    // Not a hotkey: it also takes its notice away when the battle is over.
    app.add_systems(Update, under_attack::tell_of_attacks.run_if(any_with_component::<under_attack::Notice>).run_if(crate::watch::nobody_watches));
}

/// Load every campaign mission (demos excluded) for the world map, through the
/// same loader the start-mission path uses. Reading them all takes a tenth of a
/// second in a browser, so it is one a picture while the title is up, and the
/// rest at once for who goes on.
fn load_campaign_missions(
    campaign: Res<CampaignState>,
    mut available: ResMut<campaign_menu::AvailableMissions>,
    mut left: Local<Option<Vec<String>>>,
) {
    let left = left.get_or_insert_with(crate::mission_loader::campaign_mission_ids);
    if left.is_empty() {
        return;
    }
    let now = if campaign.phase == CampaignPhase::MainMenu { 1 } else { left.len() };
    for id in left.drain(..now) {
        match crate::mission_loader::load_mission_definition(&id) {
            Ok(mission) => available.missions.push(mission),
            Err(e) => warn!("Skipping mission: {e}"),
        }
    }
    if left.is_empty() {
        available.missions.sort_by_key(|m| (m.act, m.mission_index));
        info!("Loaded {} campaign missions", available.missions.len());
    }
}
