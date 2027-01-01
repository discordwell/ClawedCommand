pub mod act_title_card;
pub mod briefing;
pub mod build_menu;
pub mod campaign_menu;
pub mod campaign_save;
pub mod cinematic;
pub mod command_line;
pub mod debrief;
pub mod dialogue;
pub mod everybody;
pub mod finger_tip;
pub mod goals;
pub mod kit;
pub mod letterbox;
pub mod notifications;
pub mod pause_menu;
pub mod portraits;
pub mod resource_bar;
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
pub mod prompt_overlay;
pub mod voice_hud;

use bevy::prelude::*;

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
            .init_resource::<dialogue::PortraitHandles>()
            .init_resource::<dialogue::HeardLines>()
            .init_resource::<goals::GoalLine>()
            .init_resource::<letterbox::InScene>()
            .init_resource::<kit::Fit>()
            .init_resource::<goals::Head>()
            .init_resource::<cc_sim::campaign::state::Talk>()
            .init_resource::<campaign_menu::AvailableMissions>()
            .init_resource::<pause_menu::PauseMenuOpen>()
            .init_resource::<debrief::DebriefState>()
            .init_resource::<act_title_card::ActTitleTimer>()
            .init_resource::<briefing::BriefingTypewriter>()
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
                    (everybody::spawn_everybody, under_attack::spawn_notice, finger_tip::spawn_tip, letterbox::spawn_letterbox),
                    briefing::spawn_briefing,
                    campaign_menu::spawn_campaign_menu,
                    debrief::spawn_debrief,
                    act_title_card::spawn_act_title_card,
                    world_map::spawn_world_map,
                    pause_menu::spawn_pause_menu,
                    campaign_save::load_campaign_save,
                    load_campaign_missions,
                ),
            )
            .add_systems(
                Update,
                (
                    resource_bar::update_resource_bar,
                    resource_bar::picture_the_food,
                    build_menu::update_placement_hint,
                    unit_panel::update_unit_panel,
                    unit_panel::update_order_buttons,
                    notifications::update_notifications,
                    dialogue::dialogue_event_reader,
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
                dialogue::tell_the_simulation.after(dialogue::dialogue_event_reader),
                dialogue::draw_dialogue.after(dialogue::dialogue_event_reader),
                (letterbox::draw_letterbox, everybody::show_everybody, everybody::place_corner).chain(),
                voices::hear_burst,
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
                ),
                (
                    crate::water_view::draw_waterlines,
                    crate::water_view::sink_figures,
                    crate::water_view::draw_floods,
                    crate::lever_view::draw_wheels,
                    crate::lever_view::size_wheel_stands,
                    crate::lever_view::draw_stations,
                ),
                crate::mission_view::place_scenery,
                (crate::mission_view::look_there, crate::mission_view::come_along)
                    .chain()
                    .after(crate::renderer::camera::camera_system),
            ),
        );
        pause_menu::register_pause_systems(app);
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
                    ),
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
            everybody::pick_everybody.run_if(any_with_component::<everybody::EverybodyButton>),
            under_attack::tell_of_attacks.run_if(any_with_component::<under_attack::Notice>),
        )
            .in_set(pause_menu::GameHotkeys),
    );
}

/// Startup system: load every campaign mission (demos excluded) for the
/// world map, through the same loader the start-mission path uses.
fn load_campaign_missions(mut available: ResMut<campaign_menu::AvailableMissions>) {
    for id in crate::mission_loader::campaign_mission_ids() {
        match crate::mission_loader::load_mission_definition(&id) {
            Ok(mission) => available.missions.push(mission),
            Err(e) => warn!("Skipping mission: {e}"),
        }
    }
    available.missions.sort_by(|a, b| {
        a.act
            .cmp(&b.act)
            .then(a.mission_index.cmp(&b.mission_index))
    });
    info!("Loaded {} campaign missions", available.missions.len());
}
