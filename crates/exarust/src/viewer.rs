//! Viewer mode: shows a level, a model or a texture with a free-fly camera.

use bevy::camera::Exposure;
use bevy::ecs::system::SystemParam;
use bevy::image::CompressedImageFormatSupport;
use bevy::input::mouse::AccumulatedMouseMotion;
use bevy::prelude::*;
use bevy::render::view::screenshot::save_to_disk;
use exa_assets::{ColorSpace, Game, ModelCache, ModelLoader, PackKind, model};
use exa_formats::character_stats::{CharacterStats, Spawn};
use exa_formats::characters::CharacterRecord;
use exa_formats::morph::Physique;
use exa_game::scene_bodies::{
    body_stats, character_muscles, character_skin_at, human_frame, physical_frame, race_muscles,
};
use exa_physics::body::RaceMuscles;

use crate::{Options, View};

/// A board pick's match, kept in process for the level change that follows:
/// the arena, its setup and the drawn weapons. The process no longer
/// restarts, so the hub's career stays the `ArenaCareer` resource.
#[derive(Resource)]
pub(crate) struct PendingArenaLaunch(pub exa_game::arena_hub_live::ArenaMatchLaunch);

/// The character-creation scene the original shows a body in: a floor and
/// two lights.
const CREATION_SCENE: &str = "sgccflr01.rfc";
/// The creation screen's camera: it looks at a target from a distance along
/// the direction of a stored eye (metres), with a vertical field of view
/// (degrees).
const CREATION_EYE: Vec3 = Vec3::new(-2.0, 2.1, 3.6);
const CREATION_TARGET: Vec3 = Vec3::new(0.0, 0.6, 0.0);
const CREATION_DISTANCE: f32 = 4.0;
const CREATION_FOV: f32 = 50.0;

pub struct ViewerPlugin;

impl Plugin for ViewerPlugin {
    fn build(&self, app: &mut App) {
        if app.world().resource::<Options>().skeleton {
            app.add_systems(Update, draw_skeleton.in_set(exa_physics::FramePhase::Gui));
        }
        app.insert_resource(ClearColor(Color::srgb(0.01, 0.01, 0.012)))
            .insert_resource(exa_world::environment::reference_ambient())
            .add_systems(Startup, setup)
            // Unordered: each stage's system sees the resource the stage
            // before inserted from the next frame on, after the world's
            // PostUpdate systems have reacted to it (the GI state does).
            // Before the animation systems, so the bodies spawned are bound
            // to their skeletons in the frame they appear.
            .add_systems(
                Update,
                (
                    apply_level_change.after(exa_game::save_live::post_loaded_player)
                        .after(exa_world::level_lifecycle::LevelChangeSystems::Teardown)
                        .after(exa_game::save_live::SaveLiveSystems::SavedSection),
                    continue_level
                        .before(exa_game::crystal_drain::collect_sources)
                        .after(finish_collision)
                        .run_if(resource_exists::<PendingLevel>),
                    finish_collision
                        .before(exa_script::run_conversations)
                        .after(arena_exit)
                        .after(exa_game::body_inventory::activate_cores)
                        .after(exa_game::save_live::bench_the_manager)
                        .after(shove_props_at_frame)
                        .after(exa_game::scene_bodies::apply_scene_commands)
                        .run_if(resource_exists::<PendingCollision>),
                    finish_dressing
                        .before(exa_game::zone_scripts::debug_exit)
                        .before(exa_game::new_game::start_on_load)
                        .before(exa_game::spectate::start_on_load)
                        .after(start_fight)
                        .after(kinesis_pick_at_frame)
                        .after(scripted_level_changes)
                        .after(exa_game::game_event_live::scripted_game_events)
                        .run_if(resource_exists::<PendingDressing>),
                    finish_lighting
                        .before(exa_game::game_event_live::scripted_game_events)
                        .after(fell_player)
                        .after(shove_at_frame)
                        .run_if(resource_exists::<PendingLighting>),
                )
                    .before(exa_anim::AnimSystems)
                    .in_set(exa_physics::FramePhase::Session),
            )
            .add_systems(
                Update,
                (apply_player_placement
                    .before(exa_game::flow::reset_level_state)
                    .in_set(exa_physics::FramePhase::Session)
                    .after(exa_game::save_live::follow_the_view), trace_placed_player
                    .in_set(exa_physics::FramePhase::Capture))
                    .chain()
                    .after(finish_lighting),
            )
            .add_systems(
                Update,
                scripted_level_changes.after(finish_lighting)
                    .run_if(|options: Res<Options>| !options.level_changes.is_empty())
                    .before(exa_world::level_lifecycle::LevelChangeSystems::Teardown)
                        .in_set(exa_physics::FramePhase::Session),
            )
            .add_systems(
                PreUpdate,
                (autowalk, press_keys)
                    .chain()
                    .after(bevy::input::InputSystems)
                    .after(crate::frame_loop::clear_keys_on_focus_change)
                    .before(exa_game::gui_keys::GuiKeySet),
            )
            .add_systems(
                Update,
                (
                    fly_camera
                        .in_set(exa_physics::FramePhase::Camera)
                        .before(exa_game::player::chase_camera),
                    screenshot_after_frames
                    .in_set(exa_physics::FramePhase::Capture),
                    (
                        fell_arena_opponents
                            .in_set(exa_physics::FramePhase::Session)
                            .before(exa_ai::brain::forget_removed)
                            .after(continue_level)
                            .after(hurt_casters),
                        fell_undead_opponent
                        .in_set(exa_physics::FramePhase::Session),
                        fell_player
                            .in_set(exa_physics::FramePhase::Session)
                            .after(fell_undead_opponent),
                        fell_nearest
                            .in_set(exa_physics::FramePhase::Session)
                            .before(exa_game::zone_scripts::check_stay_zones)
                            .after(finish_dressing)
                            .after(exa_game::script_cast::sync_contacts),
                    ),
                    give_items
                        .in_set(exa_physics::FramePhase::Session)
                        .before(exa_game::crystal_drain::collect_sources)
                        .before(exa_game::golem_alarm::return_from_alarm)
                        .after(exa_game::save_live::sync_before_level_change),
                    equip_debug_shields
                        .in_set(exa_physics::FramePhase::Session)
                        .before(exa_game::equip::apply_pending_hands)
                        .after(exa_game::equip::redress_bodies),
                    shove_at_frame
                    .in_set(exa_physics::FramePhase::Session),
                    shove_props_at_frame
                        .in_set(exa_physics::FramePhase::Session)
                        .after(exa_game::spectate::spectate_clicks)
                        .after(finish_dressing),
                    kinesis_pick_at_frame
                        .in_set(exa_physics::FramePhase::Session)
                        .before(exa_game::spectate::spectate_clicks)
                        .after(finish_lighting),
                    start_fight
                        .in_set(exa_physics::FramePhase::Session)
                        .before(exa_game::script_cast::mirror_cast)
                        .before(exa_game::script_cast::sync_contacts)
                        .after(finish_lighting),
                    launch_arena_match
                        .in_set(exa_physics::FramePhase::Session)
                        .before(exa_game::arena_fade::hold_match_launches)
                        .after(finish_dressing),
                    arena_exit
                        .in_set(exa_physics::FramePhase::Session)
                        .before(exa_game::save_live::sync_before_level_change)
                        .before(exa_game::load_reset::reset_on_level_change)
                        .after(launch_arena_match),
                    spawn_spirit_bodies
                        .in_set(exa_physics::FramePhase::Session)
                        .before(exa_game::scene_bodies::apply_scene_commands)
                        .after(exa_game::torch::lay_floor_torch),
                    spawn_summoned_demons
                        .in_set(exa_physics::FramePhase::Session)
                        .before(exa_game::save_live::post_loaded_player)
                        .after(continue_level),
                    hurt_casters
                        .in_set(exa_physics::FramePhase::Session)
                        .after(exa_game::golem_alarm::restore_saved_alarm),
                ),
            )
            // After the hand's own let-go of what it does not hold.
            .add_systems(PostUpdate, poke_mechanisms_at_frame
                .in_set(exa_physics::FramePostPhase::Prepare));
    }
}

/// A sparse rig view, using the same interpolated pose as draw_bodies.
/// Parent indices refer to physical parts, not the file's bone numbers.
fn draw_skeleton(
    time: Res<Time<Fixed>>,
    bodies: Query<&exa_physics::body::Ragdoll, With<exa_assets::BodyModel>>,
    mut lines: Gizmos<exa_game::body_overlay::BodyGizmos>,
) {
    let alpha = time.overstep_fraction();
    for body in &bodies {
        let points: Vec<Vec3> = body
            .parts
            .iter()
            .map(|p| p.drawn(alpha).translation.into())
            .collect();
        for (part, &point) in body.parts.iter().zip(&points) {
            let colour = match part.bone {
                2..=4 | 11..=13 | 17 => Color::srgb(0.13, 0.87, 1.0),
                5..=7 | 14..=16 | 18 => Color::srgb(1.0, 0.57, 0.16),
                _ => Color::WHITE,
            };
            if let Some(&parent) = part.parent.and_then(|i| points.get(i)) {
                lines.line(parent, point, colour);
            }
            lines
                .sphere(Isometry3d::from_translation(point), 0.012, colour)
                .resolution(10);
        }
    }
}

#[derive(Component)]
struct FlyCamera {
    yaw: f32,
    pitch: f32,
    speed: f32,
}

#[allow(clippy::too_many_arguments)]
fn setup(
    mut commands: Commands,
    game: Res<Game>,
    view: Res<View>,
    options: Res<Options>,
    mut cache: ResMut<ModelCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<exa_render::material::ExaMaterial>>,
    mut images: ResMut<Assets<Image>>,
    support: Option<Res<CompressedImageFormatSupport>>,
) {
    if options.arena_auto {
        commands.insert_resource(exa_game::arena_live::ArenaAutoContinue(true));
    }
    if let Some(name) = &options.open_hub_window {
        commands.insert_resource(exa_game::hub_forms::OpenHubWindow {
            name: Some(name.clone()),
            done: false,
        });
    }
    if let Some(script) = &options.manage_table {
        commands.insert_resource(script.clone());
    }
    if let Some(script) = &options.board_table {
        commands.insert_resource(script.clone());
    }
    if options.shop_buy.is_some() || options.shop_sell.is_some() {
        commands.insert_resource(exa_game::arena_hub_live::ShopBuyScript::of_trade(
            options.shop_buy,
            options.shop_sell,
        ));
    }
    if !options.hub_arsenal.is_empty() {
        commands.insert_resource(exa_game::hub_forms::HubArsenal {
            items: options.hub_arsenal.clone(),
            done: false,
        });
    }
    if !options.hub_stash.is_empty() {
        commands.insert_resource(exa_game::hub_forms::HubStash {
            items: options.hub_stash.clone(),
            done: false,
        });
    }
    if !options.hub_enter.is_empty() {
        commands.insert_resource(exa_game::arena_hub_live::HubEnter {
            slots: options.hub_enter.clone(),
            done: false,
        });
    }
    if let Some(name) = &options.hub_emblem {
        commands.insert_resource(exa_game::hub_forms::HubEmblem(Some(name.clone())));
    }
    if let Some(((name, kit), more)) = options.hub_employee_kit.split_first() {
        commands.insert_resource(exa_game::hub_forms::HubEmployeeKit {
            name: name.clone(),
            kit: kit.clone(),
            more: more.to_vec(),
            done: false,
        });
    }
    let bc = model::bc_supported(support.as_deref());
    info!("BC texture upload: {bc}");
    let mut loader = ModelLoader {
        game: &game.0,
        cache: &mut cache,
        meshes: &mut meshes,
        materials: &mut materials,
        images: &mut images,
        bc_supported: bc,
    };

    // Default pose: (position, look-at target, fly speed).
    let mut pose = (Vec3::new(0.0, 2.0, 5.0), Vec3::ZERO, 4.0);
    let mut fov = 45.0;
    match &*view {
        View::Level(name) => {
            if let Some(at) = options.torch {
                // A torch's fire (size 0.2), as a held torch burns.
                let node = commands
                    .spawn((
                        Transform::from_translation(Vec3::from(at)),
                        Visibility::default(),
                    ))
                    .id();
                exa_world::fire::spawn_fire(&mut commands, node, 0.2);
            }
            if begin_level(
                &mut commands,
                &mut loader,
                name,
                mechanism_bodies(&options),
                None,
                Vec::new(),
                None,
            ) {
                // The camera is there from the start, behind the loading
                // screen; it moves to the level's view when the load ends.
                let camera = spawn_fly_camera(&mut commands, pose, fov, &options);
                // The rooms follow the camera's target as the original's
                // do: its camera looks at a point 20 m ahead. The overview
                // (no `--camera`) shows every room.
                commands.spawn((
                    Transform::from_xyz(0.0, 0.0, -ROOM_ANCHOR_DISTANCE),
                    Visibility::default(),
                    exa_world::room_view::RoomAnchor,
                    ChildOf(camera),
                ));
                commands.insert_resource(exa_world::room_view::RoomView {
                    all: options.all_rooms || options.camera.is_none(),
                });
                return;
            }
            error!("level {name} not found in Resource.rpk");
        }
        View::Model { pack, entry } => match PackKind::from_name(pack) {
            Some(kind) => match if options.msm {
                loader.smoothed_model(kind, entry)
            } else {
                loader.model(kind, entry)
            } {
                Some(m) => {
                    exa_world::spawn_model(&mut commands, &m, Some(Transform::IDENTITY));
                    commands.spawn((
                        DirectionalLight {
                            illuminance: exa_world::environment::SUN_LUX,
                            ..default()
                        },
                        Transform::from_xyz(3.0, 6.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y),
                    ));
                }
                None => error!("model {pack}/{entry} not found"),
            },
            None => error!("unknown pack {pack}"),
        },
        View::Character { motion } => {
            if let Some(sheet) = &options.human_sheet {
                if let Err(why) =
                    sheet.spawn(&mut commands, &mut loader, options.appearance.pigment)
                {
                    error!("human sheet: {why}");
                    commands.write_message(AppExit::from_code(2));
                }
                return;
            }
            let (moveset, action) = motion
                .split_once('/')
                .unwrap_or(("Default", motion.as_str()));
            commands.insert_resource(exa_anim::Motions::load(&game));
            let race_id = options.race.unwrap_or(exa_character::HUMAN);
            let items = if race_id == exa_character::HUMAN
                && (options.appearance.seed.is_some()
                    || options.appearance.wardrobe.is_some()
                    || !options.outfit.is_empty())
            {
                exa_character::objdb_items(loader.game)
            } else {
                Vec::new()
            };
            let record = options.appearance.preview(
                race_id,
                options.physique,
                &items,
                if race_id == exa_character::HUMAN {
                    &options.outfit
                } else {
                    &[]
                },
            );
            let race = game
                .0
                .pack(PackKind::Resource)
                .and_then(|p| p.get("races.rdb"))
                .and_then(|b| exa_formats::races::parse(b).ok())
                .and_then(|races| exa_formats::races::of_character(&races, race_id).cloned());
            let (body_name, moveset) = match &race {
                // The race's own moveset stands in for the shared one.
                Some(r) if moveset == "Default" => (r.model(), r.moveset()),
                Some(r) => (r.model(), moveset),
                None => (model::BODY_MODEL.to_string(), moveset),
            };
            let physique = Physique::of_record(&record);
            let face = options.appearance.face();
            let morph = (race_id == exa_character::HUMAN
                || physique != Physique::NEUTRAL
                || options.physique.is_some())
            .then(|| {
                let mut m = exa_assets::BodyMorph::of_model(&body_name, physique);
                m.face = face;
                m
            });
            if let Some(body) = loader.morphed_model(PackKind::Resource, &body_name, morph.as_ref())
            {
                let (skin_look, skin_composite) = character_skin_at(
                    loader.cache.textures.settings().texture_detail,
                    loader.game,
                    &body_name,
                    &record,
                    race.as_ref().map_or(0, |r| r.look),
                    &physique,
                    0x0BAD_5EED,
                );
                let root = exa_world::spawn_model(&mut commands, &body, None);
                if let Some(style) = options.appearance.wardrobe
                    && race_id == exa_character::HUMAN
                {
                    commands.entity(root).insert(style);
                }
                let outfit = if race_id == exa_character::HUMAN {
                    let look =
                        exa_world::record_look(&record, |id| items.iter().find(|i| i.id == id));
                    info!(
                        "human preview: {physique:?}, hair {}, worn {:?}",
                        record.hair_style,
                        look.worn.iter().map(|w| &w.model).collect::<Vec<_>>()
                    );
                    exa_character::Outfit::from_worn(&look.worn)
                } else {
                    exa_character::Outfit::of_models(&options.outfit)
                };
                if record.hair_style != 0 {
                    if let Some(motion) = options.appearance.motion {
                        commands
                            .entity(root)
                            .insert(exa_character::hair::HairPhysics(motion));
                    }
                    if let Some(pigment) = options.appearance.pigment {
                        commands.entity(root).insert(pigment);
                    }
                    commands.entity(root).insert((
                        exa_game::creator_view::hair_of(&record, race.as_ref()),
                        exa_character::hair::PreviewHair,
                    ));
                }
                commands.entity(root).insert((
                    exa_anim::Animator::new(moveset, action),
                    exa_anim::FrameClips,
                    outfit,
                    exa_character::blood::DebugWoundTarget,
                    exa_assets::BodyModel(body_name.clone()),
                    skin_look,
                    // The preview turns toward the mouse, as the GUI's
                    // character view does.
                    exa_game::char_view::PreviewTurn::default(),
                ));
                if let Some(job) = skin_composite {
                    commands.entity(root).insert(job);
                }
                if let Some(m) = morph {
                    commands.entity(root).insert(m);
                }
                if options.race.is_none_or(|r| r == exa_character::HUMAN) {
                    commands.entity(root).insert(exa_character::WearsUnderwear);
                }
                if options.race.is_none_or(human_frame) {
                    let stats = CharacterStats::derive(
                        &record,
                        race.as_ref(),
                        Spawn {
                            story: false,
                            dead: false,
                        },
                    );
                    commands.entity(root).insert(exa_physics::body::Physical {
                        stats: body_stats(&stats),
                        race: race
                            .as_ref()
                            .map_or(RaceMuscles::HUMAN, |r| race_muscles(&r.body)),
                        ..default()
                    });
                }
                if let Some(w) = &options.weapon {
                    commands.entity(root).insert(wielded(&options, w));
                }
                // A weapon is held as the race holds it.
                if let Some(r) = &race {
                    commands
                        .entity(root)
                        .insert(exa_character::RaceWeaponry::of_race(r));
                }
                // A torch moveset shows the body holding the lit torch in
                // the hand that moveset raises.
                if let Some(hand) = exa_game::torch::TorchHand::of_moveset(moveset) {
                    commands
                        .entity(root)
                        .insert((exa_game::torch::CarriesTorch, hand));
                }
                if options.limp {
                    commands.entity(root).insert(exa_physics::body::GoLimp {
                        velocity: Some(Vec3::new(0.0, 0.5, -0.8)),
                        delay: 20,
                    });
                }
            }
            // The original's character-creation scene: its cobbled floor
            // and two lights (a white key light in front, a warm one behind),
            // no sun, the floor fading to black 2 m out, framed by its
            // camera. Its grey ambient (sRGB 0.3) only scales the voxel GI,
            // which stays dark in a scene without GI geometry: no ambient
            // reaches the body or the floor.
            match loader.model(PackKind::Resource, CREATION_SCENE) {
                Some(scene) => {
                    let root = exa_world::spawn_model(&mut commands, &scene, None);
                    commands.entity(root).insert(exa_physics::StaticGeometry);
                }
                None => error!("{CREATION_SCENE} not found in Resource.rpk"),
            }
            commands.insert_resource(exa_world::environment::ambient_light(Vec3::ZERO));
            commands.insert_resource(ClearColor(Color::BLACK));
            commands.insert_resource(exa_render::material::FadeToBlack(true));
            let eye =
                CREATION_TARGET + (CREATION_EYE - CREATION_TARGET).normalize() * CREATION_DISTANCE;
            pose = (eye, CREATION_TARGET, 2.0);
            fov = CREATION_FOV;
        }
        View::Play(name) => {
            commands.insert_resource(exa_anim::Motions::load(&game));
            let camera = spawn_chase_camera(&mut commands, &options);
            commands.insert_resource(PlayCamera(camera));
            commands.insert_resource(exa_world::room_view::RoomView {
                all: options.all_rooms,
            });
            if !begin_level(
                &mut commands,
                &mut loader,
                name,
                mechanism_bodies(&options),
                None,
                Vec::new(),
                None,
            ) {
                let start = PlayStart {
                    position: Vec3::ZERO,
                    yaw: 0.0,
                    characters: Vec::new(),
                    foes: Vec::new(),
                    arrivals: Vec::new(),
                    rebuilt: false,
                };
                place_chase_camera(&mut commands, camera, &start, &options);
                spawn_players(
                    &mut commands,
                    &mut loader,
                    &game,
                    name,
                    &start,
                    &options,
                    None,
                    None,
                    None,
                );
            }
            return;
        }
        View::Texture(name) => {
            match loader.texture(name, ColorSpace::Srgb) {
                Some((img, _)) => {
                    let quad = loader.meshes.add(Rectangle::new(4.0, 4.0));
                    let mat = loader.materials.add(
                        exa_render::material::ExaMaterial {
                            params: exa_render::material::ExaParams {
                                emissive: Vec4::ONE,
                                flags: exa_render::material::flags::EMISSIVE_MAP,
                                ..default()
                            },
                            emissive_map: Some(img),
                            ..default()
                        }
                        .with_map_flags(),
                    );
                    commands.spawn((Mesh3d(quad), MeshMaterial3d(mat)));
                }
                None => error!("texture {name} not found"),
            }
            pose = (Vec3::new(0.0, 0.0, 5.0), Vec3::ZERO, 2.0);
        }
    }

    spawn_fly_camera(&mut commands, pose, fov, &options);
}

/// How far ahead of the fly camera the rooms' anchor is (metres): the
/// original camera's distance to its target.
const ROOM_ANCHOR_DISTANCE: f32 = 20.0;

/// How long one frame may spend building the level while it loads. The rest
/// of the frame draws the loading screen and answers the window system.
const LOAD_STEP_BUDGET: std::time::Duration = std::time::Duration::from_millis(25);

/// Where the loading bar stands when the level is built, when play mode's
/// collision is built and when its characters are dressed; the lighting
/// fills the rest.
const BUILT_AT: f32 = 0.7;
const COLLIDED_AT: f32 = 0.8;
const DRESSED_AT: f32 = 0.85;

/// Longest wait for a stage after the level's build; a stage that never
/// completes must not hold the loading screen forever.
const STAGE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(60);

/// Whether a loading stage still waits. The original's load finishes every
/// stage before the game starts; Exarust gives up after [`STAGE_TIMEOUT`]
/// so a stalled stage cannot hang the game, except in a `--fixed-frames`
/// run, which must start from the same state every time (a slow machine,
/// or several games loading at once, otherwise starts with characters
/// still undressed and their gear not yet held).
fn stage_waits(since: std::time::Instant, options: &Options) -> bool {
    options.fixed_frames || since.elapsed() < STAGE_TIMEOUT
}

/// The pending [`exa_game::level_change::PlayerPlacement`] is a level
/// change's arrival for the surviving player: it is applied as soon as the
/// destination's collision is in, before the game time runs on, so the
/// player does not fall where it stood in the old level while the rest of
/// the level loads.
#[derive(Resource, Debug, Clone, Copy)]
struct ArrivalPlacement;

/// The level play mode last stood in, for the next level change's arrival
/// ([`exa_game::level_change::LevelArrival`]); a teardown with no level
/// after it clears it.
#[derive(Resource, Debug, Clone, PartialEq, Eq)]
struct LastLevel(String);

/// A level being built a step per frame, behind the loading screen.
#[derive(Resource)]
struct PendingLevel {
    load: exa_world::LevelLoad,
    name: String,
    started: std::time::Instant,
}

/// The session state a level change reads and keeps: the world character
/// store, the session's arrival words and the flow (its mode).
type ChangeSession<'w> = (
    Option<ResMut<'w, exa_game::world_characters::WorldCharacters>>,
    Option<ResMut<'w, exa_game::level_change::SessionArrival>>,
    Option<Res<'w, exa_game::flow::Flow>>,
);

/// Starts the level a [`exa_world::level_lifecycle::LevelChangeReady`] names,
/// after the lifecycle has torn the old level down. A request with no level
/// only tears down (a session leave). A load already in flight is dropped and
/// its partial level is torn down on the next change.
#[allow(clippy::too_many_arguments)]
fn apply_level_change(
    mut commands: Commands,
    game: Res<Game>,
    mut view: ResMut<View>,
    mut cache: ResMut<ModelCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<exa_render::material::ExaMaterial>>,
    mut images: ResMut<Assets<Image>>,
    support: Option<Res<CompressedImageFormatSupport>>,
    ready: Option<Res<exa_world::level_lifecycle::LevelChangeReady>>,
    mut time: ResMut<Time<Virtual>>,
    hold: Option<Res<LevelChangeHold>>,
    options: Res<Options>,
    (saved, portal): (
        Option<Res<exa_world::SavedLevelSection>>,
        Option<Res<exa_game::level_change::PortalArrival>>,
    ),
    travelling: Option<Res<exa_game::follower_travel::TravellingFollowers>>,
    (mut world, mut session_arrival, flow): ChangeSession,
    last: Option<Res<LastLevel>>,
) {
    let Some(ready) = ready else {
        return;
    };
    let level = ready.level.clone();
    let spawn = ready.spawn;
    // A transition is the story's: the practice's next fight reloads its
    // arena without a world reset too, but through the combatant load,
    // which names no previous level.
    let door = ready.door
        && flow
            .as_deref()
            .is_none_or(|flow| flow.mode == exa_game::flow::Mode::Story);
    commands.remove_resource::<exa_world::level_lifecycle::LevelChangeReady>();
    // A level that was still building is abandoned with its state.
    commands.remove_resource::<PendingLevel>();
    commands.remove_resource::<PendingCollision>();
    commands.remove_resource::<PendingDressing>();
    commands.remove_resource::<PendingLighting>();
    commands.remove_resource::<exa_ui::LoadingStatus>();
    // The old level's music, ambience and reverb end with its world. The new
    // level sets its own when it is in. A story door's music is the
    // transition's: it stopped the track when the destination's differs,
    // and the story hook keeps a track that plays on.
    if !door {
        commands.insert_resource(exa_audio::LevelMusic(String::new()));
    }
    commands.insert_resource(exa_audio::LevelAmbience(None));
    commands.insert_resource(exa_audio::LevelAmbienceBed::default());
    commands.remove_resource::<exa_audio::LevelMusicStart>();
    commands.remove_resource::<exa_audio::LevelReverb>();
    let Some(level) = level else {
        debug!("level change: the world was torn down");
        cache.clear();
        // No level is left behind: the next load comes from no level.
        commands.remove_resource::<LastLevel>();
        return;
    };
    // The arrival the destination's transition marker is matched against:
    // the entrance the change named and the id of the level it leaves.
    let previous_level = last
        .as_ref()
        .and_then(|last| {
            game.0
                .pack(PackKind::Resource)
                .and_then(|p| p.get("locales.rdb"))
                .and_then(|b| exa_formats::roles::locale_id(b, &last.0))
        })
        .unwrap_or(exa_assets::content_stream::NO_PREVIOUS_LEVEL);
    // The session's arrival words the load names its player object by
    // ([`exa_game::level_change::SessionArrival`]): a door's entrance and
    // the level it leaves; the session-start word for a respawn's load
    // (the story respawn, a pending respawn's save), so the level's
    // reconstruction device (operative kind 18) names the player; for any
    // other load the word the session last left, with no previous level.
    use exa_game::level_change::ArrivalLoad;
    let load_kind = match portal.as_deref() {
        Some(portal) if portal.without.is_some() => ArrivalLoad::Respawn,
        Some(_) => ArrivalLoad::PendingRespawn,
        None if door => ArrivalLoad::Door {
            entrance: spawn,
            previous_level,
        },
        None => ArrivalLoad::Other,
    };
    let arrival_words = Some(match session_arrival.as_mut() {
        Some(session) => session.load_words(load_kind),
        None => exa_game::level_change::SessionArrival::default().load_words(load_kind),
    });
    debug!("level change: {load_kind:?} reads the arrival words {arrival_words:x?}");
    // The arrival placement's words: the respawn's, else the change's
    // entrance and the level it leaves.
    let (entrance, previous_level) = if portal.is_some() {
        (
            exa_assets::content_stream::SESSION_START_WORD,
            exa_assets::content_stream::NO_PREVIOUS_LEVEL,
        )
    } else {
        (spawn, previous_level)
    };
    commands.insert_resource(exa_game::level_change::LevelArrival {
        entrance,
        previous_level,
    });
    // The old level's parsed models, decoded texels and painted variants are
    // no longer reachable from any entity; drop the cache so the next load
    // reads them again and the old geometry and CPU texels are freed now.
    cache.clear();
    // The surviving player must not simulate while the destination's
    // collision is built: with the old level gone it would fall out of the
    // world and die. The game time stands still until the collision is in,
    // as the original builds its new scene before the player moves again.
    let was_paused = hold
        .as_ref()
        .map_or(time.is_paused(), |hold| hold.was_paused);
    if hold.is_none() {
        commands.insert_resource(LevelChangeHold { was_paused });
        time.pause();
    }
    match &mut *view {
        View::Play(name) | View::Level(name) => *name = level.clone(),
        View::Model { .. } | View::Texture(_) | View::Character { .. } => {}
    }
    let mut loader = ModelLoader {
        game: &game.0,
        cache: &mut cache,
        meshes: &mut meshes,
        materials: &mut materials,
        images: &mut images,
        bc_supported: model::bc_supported(support.as_deref()),
    };
    info!("level change: loading {level} (spawn {spawn})");
    // A save's load hands its own section for the level; it is used once.
    let section = saved
        .as_deref()
        .filter(|saved| saved.is_for(&level))
        .map(|saved| saved.bytes.clone());
    if section.is_some() {
        commands.remove_resource::<exa_world::SavedLevelSection>();
    }
    // The live world character database's records other than the
    // player's slot (the player is spawned on its own).
    let world_characters = world.as_mut().map(|w| w.others()).unwrap_or_default();
    let from_save = section.is_some();
    let found = begin_level(
        &mut commands,
        &mut loader,
        &level,
        mechanism_bodies(&options),
        section,
        world_characters,
        arrival_words,
    );
    // The save unit's transition flow around the change: which copy the
    // destination comes from, the spawn matrix and the abort when the
    // archive lacks the level. Kept for the save path's disable flag.
    let transition = exa_game::level_transition::live_transition_from(
        &level,
        spawn,
        from_save,
        found,
        travelling.map_or(0, |t| t.travellers.len()),
    );
    debug!(
        "level change: transition flow {:?} (aborted {}, saves disabled {})",
        transition.flow.steps,
        transition.flow.aborted,
        transition.saves_disabled()
    );
    commands.insert_resource(transition);
    if !found {
        warn!("level change: {level} is not in the resource pack");
        // The original's transition returns before the import, with the
        // followers out of the old scene and nowhere to land.
        commands.remove_resource::<exa_game::follower_travel::TravellingFollowers>();
        // Nothing will build: give the game time back.
        if !was_paused {
            time.unpause();
        }
        commands.remove_resource::<LevelChangeHold>();
    }
}

/// Which mechanisms a level load makes bodies with their rules, by the
/// debug options.
fn mechanism_bodies(options: &crate::Options) -> exa_world::bodies::MechanismBodies {
    exa_world::bodies::MechanismBodies {
        doors: !options.static_doors,
        levers: !options.static_mechanisms,
        plates: !options.static_mechanisms,
        sliding: !options.static_sliding_doors,
    }
}

/// Starts loading `name` behind the loading screen; `false` when the level
/// is not there.
fn begin_level(
    commands: &mut Commands,
    loader: &mut ModelLoader,
    name: &str,
    mechanism_bodies: exa_world::bodies::MechanismBodies,
    saved: Option<std::sync::Arc<[u8]>>,
    world_characters: Vec<exa_formats::characters::CharacterRecord>,
    arrival_words: Option<(u32, u32)>,
) -> bool {
    let Some(mut load) = exa_world::LevelLoad::begin_from(commands, loader, name, saved) else {
        return false;
    };
    load.mechanism_bodies = mechanism_bodies;
    // The session's arrival word and previous level the load names the
    // placed player by (a respawn's session-start word: the level's
    // reconstruction device).
    if let Some((arrival, previous_level)) = arrival_words {
        load.arrival = arrival;
        load.previous_level = previous_level;
    }
    // The level's world references are looked up in the live world
    // character database.
    load.world_characters = world_characters;
    commands.insert_resource(exa_ui::LoadingStatus {
        title: format!("Loading {name}"),
        stage: load.stage().into(),
        fraction: 0.0,
    });
    commands.insert_resource(PendingLevel {
        load,
        name: name.to_string(),
        started: std::time::Instant::now(),
    });
    true
}

/// Builds the next part of the pending level; when it is in, sets up the
/// view around it and moves on to the stages that follow (play mode's
/// collision and characters, then the lighting).
#[allow(clippy::too_many_arguments)]
fn continue_level(
    mut commands: Commands,
    game: Res<Game>,
    view: Res<View>,
    options: Res<Options>,
    mut pending: ResMut<PendingLevel>,
    mut status: Option<ResMut<exa_ui::LoadingStatus>>,
    mut cache: ResMut<ModelCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<exa_render::material::ExaMaterial>>,
    mut images: ResMut<Assets<Image>>,
    support: Option<Res<CompressedImageFormatSupport>>,
    mut flies: Query<(&mut Transform, &mut FlyCamera)>,
    play_camera: Option<Res<PlayCamera>>,
    gi: Res<exa_world::gi_volume::GiSettings>,
    mut arena_picks: ResMut<exa_game::arena_match::ArenaPicks>,
    pending_arena: PendingArena<'_>,
) {
    let landing = pending_arena.landing.as_deref();
    let career = pending_arena.career.as_deref();
    let launch = pending_arena.launch.as_deref().map(|launch| &launch.0);
    // A respawn's portal placement is a flow placement too: no arrival
    // marker moves the player then.
    let placed = pending_arena.placement.is_some() || pending_arena.portal.is_some();
    let arrival = pending_arena
        .arrival
        .as_deref()
        .copied()
        .map(|arrival| (arrival, placed));
    let mut loader = ModelLoader {
        game: &game.0,
        cache: &mut cache,
        meshes: &mut meshes,
        materials: &mut materials,
        images: &mut images,
        bc_supported: model::bc_supported(support.as_deref()),
    };
    let (root, info) = match pending.load.step(
        &mut commands,
        &mut loader,
        exa_physics::job_wait::budget(LOAD_STEP_BUDGET),
    ) {
        exa_world::LoadProgress::Loading { stage, fraction } => {
            if let Some(status) = status.as_mut() {
                status.stage = stage.to_string();
                status.fraction = fraction * BUILT_AT;
            }
            return;
        }
        exa_world::LoadProgress::Finished(root, info) => (root, *info),
    };
    commands.remove_resource::<PendingLevel>();
    let name = pending.name.clone();
    if let Some(portal) = pending_arena.portal.as_deref().copied() {
        place_at_portal(&mut commands, &name, portal, info.player_frame);
    }
    info!(
        "level {name}: {} props ({} missing), {} placed objects ({} missing), {} lights, {} bodies asleep in the solver ({} parts, {} of them hung from the world by links; static: {} mechanisms, {} of static props), grid {:?}, terrain {:?}, loaded in {:.1?}",
        info.props,
        info.missing_props,
        info.placed_objects,
        info.missing_objects,
        info.lights,
        info.bodies.registered,
        info.bodies.parts,
        info.bodies.hung,
        info.bodies.mechanisms,
        info.bodies.static_props,
        info.grid,
        info.terrain,
        pending.started.elapsed()
    );
    match &*view {
        View::Play(_) => {
            play_level(
                &mut commands,
                &name,
                root,
                info,
                play_camera.map(|c| c.0),
                &options,
                &mut arena_picks,
                landing,
                career,
                launch,
                arrival,
            );
            // A landing plan is used once, and so is the arrival.
            commands.remove_resource::<exa_game::level_transition::PendingLanding>();
            commands.remove_resource::<exa_game::level_change::LevelArrival>();
        }
        _ => {
            begin_lighting(&mut commands, &gi, BUILT_AT);
            let centre = (info.bounds_min + info.bounds_max) * 0.5;
            let size = (info.bounds_max - info.bounds_min).max_element().max(10.0);
            let pose = (
                centre + Vec3::new(0.0, size * 0.35, size * 0.45),
                centre,
                8.0,
            );
            let transform = fly_transform(pose, &options);
            let (yaw, pitch, _) = transform.rotation.to_euler(EulerRot::YXZ);
            for (mut t, mut cam) in &mut flies {
                *t = transform;
                *cam = FlyCamera {
                    yaw,
                    pitch,
                    speed: pose.2,
                };
            }
        }
    }
}

/// The free-fly camera at `pose` (position, look-at target, fly speed),
/// unless `--camera` places it, with a vertical field of view (degrees)
/// unless `--fov` sets it.
fn spawn_fly_camera(
    commands: &mut Commands,
    pose: (Vec3, Vec3, f32),
    fov: f32,
    options: &Options,
) -> Entity {
    let transform = fly_transform(pose, options);
    let (yaw, pitch, _) = transform.rotation.to_euler(EulerRot::YXZ);
    let camera = commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: options.fov.unwrap_or(fov).to_radians(),
            ..default()
        }),
        Exposure {
            ev100: options.ev100,
        },
        transform,
        FlyCamera {
            yaw,
            pitch,
            speed: pose.2,
        },
    ));
    let camera = camera.id();
    if !options.no_supersample {
        commands
            .entity(camera)
            .insert(exa_render::supersample::Supersample);
    }
    camera
}

/// Where the fly camera stands for `pose`, unless `--camera` places it.
fn fly_transform(pose: (Vec3, Vec3, f32), options: &Options) -> Transform {
    match options.camera {
        Some([x, y, z, yaw, pitch]) => Transform::from_xyz(x, y, z).with_rotation(
            Quat::from_euler(EulerRot::YXZ, yaw.to_radians(), pitch.to_radians(), 0.0),
        ),
        None => Transform::from_translation(pose.0).looking_at(pose.1, Vec3::Y),
    }
}

/// Play mode's camera, spawned behind the loading screen.
#[derive(Resource)]
struct PlayCamera(Entity);

/// Play mode's chase camera; it follows the player once there is one.
/// `--camera` puts a fixed camera there instead, for unattended shots (the
/// right mouse button and WASD fly it, as in the other views).
fn spawn_chase_camera(commands: &mut Commands, options: &Options) -> Entity {
    if options.camera.is_some() {
        let camera = spawn_fly_camera(commands, (Vec3::ZERO, Vec3::NEG_Z, 4.0), 45.0, options);
        commands.entity(camera).insert(SpatialListener::new(0.3));
        return camera;
    }
    let camera = commands
        .spawn((
            Camera3d::default(),
            Exposure {
                ev100: options.ev100,
            },
            Transform::from_xyz(0.0, 4.0, 4.0),
            exa_game::player::ChaseCamera::default(),
            SpatialListener::new(0.3),
        ))
        .id();
    if !options.no_supersample {
        commands
            .entity(camera)
            .insert(exa_render::supersample::Supersample);
    }
    camera
}

/// Where play mode starts: the player's feet and facing, and the level's
/// placed characters.
struct PlayStart {
    position: Vec3,
    yaw: f32,
    characters: Vec<exa_world::PlacedCharacter>,
    /// An arena match's opponent places (`--arena-match`); empty for the
    /// one duellist of `--opponent`.
    foes: Vec<exa_world::start::Start>,
    /// The followers a door's change carried, already placed around the
    /// player ([`exa_game::follower_travel`]); empty otherwise.
    arrivals: Vec<exa_game::follower_travel::Traveller>,
    /// The new player is the respawn's rebuild
    /// ([`exa_game::save_live::RebuiltPlayer`]): it holds only what its
    /// record's hands hold, without Exarust's carried torch.
    rebuilt: bool,
}

/// Play mode around a loaded level: its music, the player's start and the
/// camera behind it. The level's collision is built next, behind the
/// loading screen, before anyone stands on it.
#[allow(clippy::too_many_arguments)]
fn play_level(
    commands: &mut Commands,
    name: &str,
    root: Entity,
    info: exa_world::LevelInfo,
    camera: Option<Entity>,
    options: &Options,
    arena_picks: &mut exa_game::arena_match::ArenaPicks,
    landing: Option<&exa_game::level_transition::PendingLanding>,
    career: Option<&exa_game::hub_windows::ArenaCareer>,
    launch: Option<&exa_game::arena_hub_live::ArenaMatchLaunch>,
    arrival: Option<(exa_game::level_change::LevelArrival, bool)>,
) {
    commands.entity(root).insert(exa_physics::StaticGeometry);
    commands.insert_resource(LastLevel(name.to_string()));
    // The level's alarm zones; a level start disarms the alarm.
    if !info.alarm_volumes.is_empty() {
        info!("level {name}: {} alarm zones", info.alarm_volumes.len());
    }
    commands.insert_resource(exa_game::golem_alarm::AlarmVolumes(
        info.alarm_volumes.clone(),
    ));
    // The alarm is the simulation's: the reset is a posted write (the
    // frame's copy at once, the simulation's at its next step).
    commands.queue(exa_game::golem_alarm::reset_at_level_start);
    // The level's script zones (the story's checkpoint zone among them).
    for zone in &info.script_volumes {
        info!(
            "level {name}: script zone {} at {:?} cm (half {:?}): {}",
            zone.zone_id,
            zone.bounds.centre,
            zone.bounds.half_extents,
            String::from_utf8_lossy(&zone.script)
        );
    }
    commands.insert_resource(exa_game::zone_scripts::ScriptVolumes(
        info.script_volumes.clone(),
    ));
    // Its stay zones (the memory fragments) and its exits.
    for zone in &info.stay_volumes {
        info!(
            "level {name}: stay zone {} at {:?} cm (half {:?}): {}",
            zone.zone_id,
            zone.bounds.centre,
            zone.bounds.half_extents,
            String::from_utf8_lossy(&zone.script)
        );
    }
    for zone in &info.exit_volumes {
        info!(
            "level {name}: exit zone {} at {:?} cm (half {:?}): level {} ({:?}) entrance {}{}",
            zone.name,
            zone.bounds.centre,
            zone.bounds.half_extents,
            zone.exit.level,
            zone.destination,
            zone.exit.entrance,
            if zone.exit.flagged { ", flagged" } else { "" }
        );
    }
    commands.insert_resource(exa_game::zone_scripts::StayVolumes(
        info.stay_volumes.clone(),
    ));
    commands.insert_resource(exa_game::zone_scripts::ExitVolumes(
        info.exit_volumes.clone(),
    ));
    // An arena match draws its track as the original's match start does:
    // the roll is the reversed counter, and the arena is the one named on
    // the command line, so the arena draw is not run. The hub's track is
    // the hub entry's (`exa_game::arena_hub_live`), which runs once the
    // level is in.
    commands.remove_resource::<exa_audio::LevelMusicStart>();
    let (track, volume) = if exa_game::arena_match::arena_index(name).is_some() {
        use exa_game::arena_match::{counter_now, pick_track};
        let mut roll = (counter_now() as u32).swap_bytes();
        let track = pick_track(&mut arena_picks.tracks, &mut roll, false, false);
        info!("arena match music: {} at {}", track.name, track.volume);
        (track.name.to_ascii_lowercase(), track.volume)
    } else {
        (
            exa_audio::music_for_level(name).to_string(),
            exa_audio::music_volume_for_level(name),
        )
    };
    // A story level's track is the story hook's, which plays only a track
    // that differs from the one playing.
    if exa_game::arena_match::arena_index(name).is_none() && exa_audio::is_story_level(name) {
        commands.insert_resource(exa_audio::StoryMusicHook);
    } else {
        commands.remove_resource::<exa_audio::StoryMusicHook>();
    }
    commands.insert_resource(exa_audio::LevelMusic(track));
    commands.insert_resource(exa_audio::LevelMusicVolume(volume));
    // An arena match: a duel with `--opponent`, or the match the hub's
    // board launched, laid out around the arena's spawn spot. The launch's
    // setup and drawn weapons are the ones the board picked, kept in
    // process instead of in a hand-off file.
    let arena = exa_game::arena_match::arena_index(name);
    let setup = exa_game::arena_live::setup_from(
        launch.map(|launch| exa_game::arena_live::MatchSetup {
            template: launch.template,
            level: launch.level,
            tier: launch.tier,
            tournament: launch.tournament,
            player: launch.player,
            prize: launch.prize,
            weapon_variants: (launch.weapon_variants != [0; 3]).then_some(launch.weapon_variants),
        }),
        options.arena_match.unwrap_or(1),
        options.arena_level,
        options.arena_tier,
    );
    let template = setup.template;
    let spawn_at = arena.map_or([0.0; 3], |index| {
        exa_game::arena_match::ARENA_MAPS[index].spawn
    });
    let matching = launch.is_some() || options.opponent || options.arena_match.is_some();
    let layout = match arena {
        Some(index) if matching => exa_game::match_layout::layout(
            template,
            setup.level,
            setup.tier,
            exa_game::arena_match::ARENA_MAPS[index].spawn,
        ),
        _ => Vec::new(),
    };
    if arena.is_some() && matching {
        // A launched tournament draws each side's weapon from the event
        // row while its record is generated; `--arena-match` names the
        // command line's weapons instead.
        let weapons = match launch {
            Some(_) => Vec::new(),
            None => options.arena_weapons.clone(),
        };
        let rivals = launch.map_or([0; 16], |launch| launch.rivals);
        commands.insert_resource(exa_game::arena_match::ArenaMatch::begin_match(
            template,
            spawn_at,
            setup.level,
            setup.tier,
            setup.tournament,
            setup.player,
        ));
        commands.insert_resource(
            exa_game::arena_live::ArenaScene::new(
                template,
                spawn_at,
                setup.level,
                setup.tier,
                setup.tournament,
                setup.player,
                weapons,
                setup.prize,
                career,
            )
            .with_weapon_variants(setup.weapon_variants)
            .with_rivals(rivals)
            .with_entrants(launch.map_or_else(Vec::new, |launch| launch.entrants.clone()))
            .with_event_hands(launch.and_then(|launch| launch.event_hands)),
        );
    } else {
        commands.remove_resource::<exa_game::arena_match::ArenaMatch>();
        commands.remove_resource::<exa_game::arena_live::ArenaScene>();
    }
    // The launch is used once: a later load of another arena starts no match
    // unless a new board pick asks for one.
    commands.remove_resource::<PendingArenaLaunch>();
    commands.insert_resource(exa_audio::LevelAmbience(exa_audio::ambience_for_level(
        name,
    )));
    commands.insert_resource(exa_audio::LevelAmbienceBed::default());
    commands.insert_resource(exa_audio::LevelReverb::for_level(
        matches!(
            exa_world::environment::level_preset(name),
            exa_world::environment::LevelPreset::Outdoor { .. }
        ),
        info.reverb_decay,
    ));
    commands.insert_resource(exa_game::hud::HeartbeatRule {
        allowed: options.heartbeat || exa_game::hud::heartbeat_allowed(name),
    });
    // The original's start where it fixes one, else a floored cell.
    let (mut position, yaw) = match exa_world::start::player_start(name) {
        Some(s) => (s.position, s.yaw),
        None => (
            info.spawn
                .unwrap_or((info.bounds_min + info.bounds_max) * 0.5),
            0.0,
        ),
    };
    let mut yaw = yaw;
    // The level's own start is cast onto the floor once the collision is in
    // (the original's start of play without a player); a match layout, a
    // landing plan or `--at` place the player themselves.
    let mut cast_start = StartCast::Level;
    // The player's own entry is stood here; the other bodies are the scene
    // generator's (a generated opponent, the Beast, the other entrants).
    let foes = Vec::new();
    if launch.is_some() || options.arena_match.is_some() {
        use exa_game::match_layout::Fighter;
        let start_of = |place: &exa_game::match_layout::Place| exa_world::start::Start {
            position: Vec3::from_array(place.position) / 100.0,
            yaw: place.forward[0].atan2(place.forward[2]),
        };
        let player_entry = setup.player.unwrap_or(0);
        for slot in &layout {
            match slot.who {
                Fighter::Ours(index) if index == player_entry => {
                    // The elimination and reserve setups snap our spot to
                    // the floor; the others leave it where it is.
                    cast_start = if exa_game::match_layout::snaps_our_spot(template) {
                        StartCast::ArenaSnap
                    } else {
                        StartCast::None
                    };
                    let at = start_of(&slot.place);
                    position = at.position;
                    yaw = at.yaw;
                }
                _ => {}
            }
        }
        if layout.is_empty() {
            warn!("arena match: template {template} lays out nobody here");
        }
    }
    // A save's landing plan puts the player where the level change placed
    // them, instead of the level's own start; it is used once.
    if let Some((at, heading)) = landing.and_then(|landing| landing.player) {
        position = Vec3::from_array(at);
        yaw = heading;
        cast_start = StartCast::None;
    }
    // A level change into a story level stands the player at the arrival
    // marker. The flow's own placement (a story start, a continue), a
    // save's landing plan and an arena's layout come first; with no marker
    // matching the level's own start stays. The placement is posted for the
    // surviving player, which the simulation otherwise keeps where it stood
    // in the old level.
    let arena = exa_game::arena_hub_live::is_hub_level(name)
        || exa_game::arena_match::arena_index(name).is_some();
    let arriving = arrival.filter(|&(_, placed)| {
        !placed
            && !arena
            && landing.and_then(|landing| landing.player).is_none()
            && launch.is_none()
            && options.arena_match.is_none()
    });
    if let Some((arrival, _)) = arriving {
        // A teleporter journey arrives at the operative the stream adopted
        // as the player's object; any other level change at its marker.
        let journey = exa_game::level_change::journey_placement(arrival, info.player_frame);
        if let Some(at) = journey {
            info!(
                "level {name}: the journey stands the player at the adopted operative {} (yaw {:.1} deg)",
                at.position,
                at.yaw.to_degrees()
            );
        }
        match journey
            .or_else(|| exa_game::level_change::arrival_placement(&info.player_markers, arrival))
        {
            Some(at) => {
                info!(
                    "level {name}: the arrival marker for entrance {} from level {} stands the player at {} (yaw {:.1} deg)",
                    arrival.entrance,
                    arrival.previous_level,
                    at.position,
                    at.yaw.to_degrees()
                );
                position = at.position;
                yaw = at.yaw;
            }
            None => info!(
                "level {name}: no arrival marker for entrance {} from level {} among {}; the level's start stays",
                arrival.entrance,
                arrival.previous_level,
                info.player_markers.len()
            ),
        }
        commands.insert_resource(exa_game::level_change::PlayerPlacement { position, yaw });
        commands.insert_resource(ArrivalPlacement);
    }
    // `--at` places the first level's player; a level change has its own
    // arrival.
    if let Some(at) = options.at.filter(|_| arrival.is_none()) {
        position = Vec3::from_array(at);
        cast_start = StartCast::None;
    }
    info!("level {name}: player starts at {position}");
    let start = PlayStart {
        position,
        yaw,
        characters: info.characters,
        foes,
        arrivals: Vec::new(),
        rebuilt: false,
    };
    if let Some(camera) = camera {
        place_chase_camera(commands, camera, &start, options);
    }
    commands.insert_resource(exa_ui::LoadingStatus {
        title: format!("Loading {name}"),
        stage: "collision".into(),
        fraction: BUILT_AT,
    });
    commands.insert_resource(PendingCollision {
        root,
        name: name.to_string(),
        start,
        cast_start,
        since: std::time::Instant::now(),
        streamed: None,
    });
}

/// The chase camera, waiting behind the loading screen: it starts behind
/// the player, facing the way the player does. A fixed `--camera` stays.
fn place_chase_camera(
    commands: &mut Commands,
    camera: Entity,
    start: &PlayStart,
    options: &Options,
) {
    if options.camera.is_some() {
        return;
    }
    commands.entity(camera).insert((
        Transform::from_translation(start.position + Vec3::new(0.0, 4.0, 4.0)),
        exa_game::player::ChaseCamera::behind(start.yaw),
    ));
}

/// The arena state a level change carries: a save's landing, the career the
/// running process keeps, and the board pick's launch when one is waiting.
#[derive(SystemParam)]
pub(crate) struct PendingArena<'w> {
    landing: Option<Res<'w, exa_game::level_transition::PendingLanding>>,
    career: Option<Res<'w, exa_game::hub_windows::ArenaCareer>>,
    launch: Option<Res<'w, PendingArenaLaunch>>,
    arrival: Option<Res<'w, exa_game::level_change::LevelArrival>>,
    placement: Option<Res<'w, exa_game::level_change::PlayerPlacement>>,
    portal: Option<Res<'w, exa_game::level_change::PortalArrival>>,
}

/// A respawn's placement once its level is in: the object the load named
/// as the player (the reconstruction device) is the respawn portal, which
/// the flow records; the player is placed at its frame 15 cm up (settling
/// as asked), or at the arrival's fallback when the level names none (the
/// story respawn's origin; a pending respawn's load keeps the saved
/// placement).
fn place_at_portal(
    commands: &mut Commands,
    name: &str,
    portal: exa_game::level_change::PortalArrival,
    frame: Option<(Vec3, [[f32; 3]; 3])>,
) {
    commands.remove_resource::<exa_game::level_change::PortalArrival>();
    let (placement, found) = portal.resolve(frame);
    match found {
        Some(raw) => {
            info!(
                "level {name}: the respawn portal is at {:?} cm; the player stands 15 cm over it",
                raw.position
            );
            commands.queue(move |world: &mut World| {
                if let Some(mut flow) = world.get_resource_mut::<exa_game::flow::Flow>() {
                    flow.respawn_portal = Some(raw);
                }
            });
            if portal.settle > 0 {
                commands.insert_resource(exa_game::level_change::PlacedSettle(portal.settle));
            }
        }
        None => info!(
            "level {name}: no respawn portal; the player stands at {}",
            placement.map_or("the placement it had".to_string(), |p| format!(
                "{:?} cm",
                p.position
            ))
        ),
    }
    if let Some(placement) = placement {
        // The original puts the pelvis at the portal's frame 15 cm up (or
        // the respawn's identity frame there): the frame's height is the
        // pelvis's own, with no floor probe.
        commands.insert_resource(exa_game::level_change::PlayerPlacement::of_flow(&placement));
        commands.insert_resource(exa_game::level_change::PlacedFrame(
            exa_game::limp::FrameHeight::Given,
        ));
    }
}

/// Play mode waiting for the level's collision, behind the loading screen.
/// The game time a level change stopped while the destination's collision
/// is built, and whether it was already paused before.
#[derive(Resource)]
struct LevelChangeHold {
    was_paused: bool,
}

/// How a new player's start is put on the floor once the collision is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StartCast {
    /// The level's own start: the original's start of play casts it onto
    /// the floor ([`exa_world::start::cast_onto_floor`]).
    Level,
    /// An elimination or reserve match's spot: the arena's snap, 5 cm over
    /// the floor ([`exa_world::start::arena_snap`]).
    ArenaSnap,
    /// A landing plan, `--at` or another match spot: kept as it is.
    None,
}

#[derive(Resource)]
struct PendingCollision {
    root: Entity,
    name: String,
    start: PlayStart,
    /// How the line cast places a new player at the start.
    cast_start: StartCast,
    since: std::time::Instant,
    /// The level characters' bodies handed to the content stream while the
    /// collision builds: when, how many, and how many came back.
    streamed: Option<StreamedBodies>,
}

/// The level characters' bodies on the content stream's thread.
struct StreamedBodies {
    posted: std::time::Instant,
    count: usize,
    arrived: usize,
    /// The thread's build time of the arrived ones.
    built: std::time::Duration,
}

/// The level characters' bodies for the content stream's streamed pass:
/// each character's body model morphed by its record's physique, as
/// [`spawn_placed_characters`] asks for it, once per model variant and
/// only when it is not built yet.
fn streamed_bodies(
    loader: &mut ModelLoader,
    characters: &[exa_world::PlacedCharacter],
) -> Vec<exa_game::content_requests::StreamedBody> {
    let races = loader
        .game
        .pack(PackKind::Resource)
        .and_then(|p| p.get("races.rdb"))
        .and_then(|b| exa_formats::races::parse(b).ok())
        .unwrap_or_default();
    let mut keys = std::collections::HashSet::new();
    let mut bodies = Vec::new();
    for c in characters {
        let race = exa_formats::races::of_character(&races, c.race);
        let model_name = race.map_or_else(|| model::BODY_MODEL.to_string(), |r| r.model());
        let morph = exa_assets::BodyMorph::of_model(
            &model_name,
            exa_formats::morph::Physique::of_record(&c.record),
        );
        let key = loader.morphed_key(PackKind::Resource, &model_name, Some(&morph));
        if !keys.insert(key)
            || loader
                .loaded_morphed_model(PackKind::Resource, &model_name, Some(&morph))
                .is_some()
        {
            continue;
        }
        bodies.push(exa_game::content_requests::StreamedBody {
            job: loader.pending_morphed_job(PackKind::Resource, &model_name, Some(&morph)),
            position: c.position,
        });
    }
    bodies
}

/// What a new player is made from: the level change's hold, the created
/// character and a loaded save's player.
type SpawnSources<'w> = (
    Option<Res<'w, LevelChangeHold>>,
    Option<Res<'w, exa_game::creator_screen::CreatedCharacter>>,
    Option<Res<'w, exa_game::save_live::SavedPlayer>>,
    Option<Res<'w, exa_game::save_live::LoadedPlayerStream>>,
    Option<Res<'w, exa_game::content_requests::ContentRequests>>,
    Option<Res<'w, exa_game::save_live::RebuiltPlayer>>,
);

/// What a door's change carries into the destination's spawn: the
/// migration list and the flow's placement of the player, which the
/// followers are placed around.
type ArrivalSources<'w> = (
    Option<Res<'w, exa_game::follower_travel::TravellingFollowers>>,
    Option<Res<'w, exa_game::level_change::PlayerPlacement>>,
    Option<Res<'w, ArrivalPlacement>>,
);

/// How long the player spawn waits on the loaded player's character
/// request before it builds the body itself.
const STREAM_PLAYER_WAIT: std::time::Duration = std::time::Duration::from_secs(30);

/// Spawns the player and the level's characters once the level's collision
/// is built (the level root loses its `StaticGeometry`).
#[allow(clippy::too_many_arguments)]
fn finish_collision(
    mut commands: Commands,
    game: Res<Game>,
    options: Res<Options>,
    mut pending: ResMut<PendingCollision>,
    building: Query<(), With<exa_physics::StaticGeometry>>,
    (progress, frame_physics, menu): (
        Res<exa_physics::StaticBuild>,
        Res<exa_physics::collision_share::FramePhysics>,
        Option<Res<exa_game::level_change::MenuSceneView>>,
    ),
    mut status: Option<ResMut<exa_ui::LoadingStatus>>,
    mut cache: ResMut<ModelCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<exa_render::material::ExaMaterial>>,
    mut images: ResMut<Assets<Image>>,
    support: Option<Res<CompressedImageFormatSupport>>,
    players: Query<(Entity, &mut Transform), With<exa_game::player::Player>>,
    mut bodies: Query<
        &mut Transform,
        (
            With<exa_game::player::PlayerBody>,
            Without<exa_game::player::Player>,
        ),
    >,
    (mut time, (travelling, placement, arrival)): (ResMut<Time<Virtual>>, ArrivalSources),
    (hold, created, saved, streamed, requests, rebuilt): SpawnSources,
) {
    // The level's characters go to the content stream's streamed pass
    // while the collision builds (the original hands the level's character
    // chunk to its stream thread, which builds them nearest the player
    // first); the pump hands each body over as it is built and it is added
    // to the model cache here, where the spawn below finds it.
    if let Some(requests) = requests.as_deref() {
        let mut loader = ModelLoader {
            game: &game.0,
            cache: &mut cache,
            meshes: &mut meshes,
            materials: &mut materials,
            images: &mut images,
            bc_supported: model::bc_supported(support.as_deref()),
        };
        if pending.streamed.is_none() {
            let bodies = streamed_bodies(&mut loader, &pending.start.characters);
            let count = bodies.len();
            if count > 0 {
                info!(
                    "content stream: {count} level character bodies handed to the stream thread (nearest {} first)",
                    pending.start.position
                );
                requests.stream_characters(pending.start.position, bodies);
            }
            pending.streamed = Some(StreamedBodies {
                posted: std::time::Instant::now(),
                count,
                arrived: 0,
                built: std::time::Duration::ZERO,
            });
        }
        let ready = requests.take_streamed();
        if !ready.is_empty()
            && let Some(streamed) = pending.streamed.as_mut()
        {
            for built in ready {
                streamed.arrived += 1;
                streamed.built += built.took;
                loader.finish_model(built.model);
            }
        }
    }
    if building.contains(pending.root) {
        if stage_waits(pending.since, &options) {
            if let Some(status) = status.as_mut() {
                status.fraction = BUILT_AT + (COLLIDED_AT - BUILT_AT) * progress.fraction();
            }
            return;
        }
        warn!("level collision still building after {STAGE_TIMEOUT:?}; starting anyway");
    }
    // A loaded save's player was posted to the content stream's character
    // ring: the spawn fetches its body, waiting while the stream thread
    // builds it (the original's import spins on the fetch).
    if let (Some(stream), Some(requests)) = (streamed.as_deref(), requests.as_deref()) {
        let Some(posted) = stream.posted else {
            return;
        };
        let request = stream.request;
        match requests.fetch_character(request.owner, request.scene) {
            Some(built) => {
                let started = std::time::Instant::now();
                let mut loader = ModelLoader {
                    game: &game.0,
                    cache: &mut cache,
                    meshes: &mut meshes,
                    materials: &mut materials,
                    images: &mut images,
                    bc_supported: model::bc_supported(support.as_deref()),
                };
                let key = built.key.clone();
                loader.finish_model(built.model);
                info!(
                    "content stream: the loaded player is fetched {:.1} ms after its post (body {key} built off the main thread in {:.1} ms, its assets added in {:.1} ms)",
                    posted.elapsed().as_secs_f64() * 1000.0,
                    built.took.as_secs_f64() * 1000.0,
                    started.elapsed().as_secs_f64() * 1000.0
                );
                commands.remove_resource::<exa_game::save_live::LoadedPlayerStream>();
            }
            None if posted.elapsed() < STREAM_PLAYER_WAIT => return,
            None => {
                warn!(
                    "content stream: the loaded player is not built after {STREAM_PLAYER_WAIT:?}; the spawn builds it"
                );
                commands.remove_resource::<exa_game::save_live::LoadedPlayerStream>();
            }
        }
    }
    if let (Some(requests), Some(streamed)) = (requests.as_deref(), pending.streamed.as_ref())
        && streamed.count > 0
    {
        // The spawn does not wait: what the thread has not built yet the
        // spawn builds itself, as before.
        let left = requests.end_streamed_characters();
        info!(
            "content stream: {} of {} level character bodies built on the stream thread ({:.1} ms there) in the {:.0} ms before the spawn; {} not started",
            streamed.arrived,
            streamed.count,
            streamed.built.as_secs_f64() * 1000.0,
            streamed.posted.elapsed().as_secs_f64() * 1000.0,
            left
        );
    }
    commands.remove_resource::<PendingCollision>();
    // The respawn's rebuild: the original spawns the player at the respawn
    // portal from the stripped record. The new body starts at the portal's
    // placement (the placement still lays it there once the load ends);
    // from the level's own start it stood outside the level's rooms, drawn
    // in the dark, until the step placed it (F564).
    if rebuilt.is_some() && players.is_empty() {
        commands.remove_resource::<exa_game::save_live::RebuiltPlayer>();
        pending.start.rebuilt = true;
        if let Some(placement) = placement.as_deref() {
            info!(
                "level start: the rebuilt player starts at the respawn placement {} (yaw {:.1} deg) instead of {}",
                placement.position,
                placement.yaw.to_degrees(),
                pending.start.position
            );
            pending.start.position = placement.position;
            pending.start.yaw = placement.yaw;
        }
    }
    // A new player at the level's own start: the original casts its start
    // onto the floor before it adds the player there.
    if pending.cast_start != StartCast::None && players.is_empty() {
        let from = pending.start.position;
        let cast = |at, dir, reach| frame_physics.0.line_cast(at, dir, reach);
        let placed = match pending.cast_start {
            StartCast::ArenaSnap => exa_world::start::arena_snap(from, cast),
            _ => exa_world::start::cast_onto_floor(from, cast),
        };
        match placed {
            Some(at) => {
                info!("level start: the line cast puts the player at {at} (from {from})");
                pending.start.position = at;
            }
            None => info!("level start: the line cast meets nothing under {from}"),
        }
    }
    if let Some(hold) = hold {
        if !hold.was_paused {
            time.unpause();
        }
        commands.remove_resource::<LevelChangeHold>();
    }
    // The followers a door's change carried land around the player: on
    // the flow's placement (its probed feet and the portal's heading) when
    // there is one, else at the level's start with the identity frame.
    if let Some(travelling) = travelling.as_deref() {
        let cast = |at, dir, reach| frame_physics.0.line_cast(at, dir, reach);
        let (player, heading) = match placement.as_deref() {
            Some(placement) => (
                exa_game::save_level::landing_feet(placement.position, cast),
                Some(placement.yaw),
            ),
            None => (pending.start.position, None),
        };
        let at = exa_game::follower_travel::arrival_positions(
            player,
            exa_game::follower_travel::spawn_frame(heading),
            travelling.travellers.len(),
            cast,
        );
        pending.start.arrivals = travelling
            .travellers
            .iter()
            .zip(at)
            .map(|(traveller, at)| {
                let mut traveller = traveller.clone();
                traveller.placed.position = at;
                traveller.placed.yaw = exa_game::follower_travel::arrival_yaw(heading);
                traveller
            })
            .collect();
        // The transition spawns the player at the matrix before its
        // followers. With no flow placement (the debug `--level-change`)
        // the level's start is that matrix's position; the placement posts
        // it to the simulation too, which otherwise keeps the surviving
        // player where it stood in the old level.
        if placement.is_none() && !players.is_empty() {
            commands.insert_resource(exa_game::level_change::PlayerPlacement {
                position: pending.start.position,
                yaw: pending.start.yaw,
            });
        }
        commands.remove_resource::<exa_game::follower_travel::TravellingFollowers>();
    }
    // The main menu's background scene has no player: the surviving one
    // stays out of the scene ([`exa_game::level_change`]) and the view
    // stands at the load's fixed camera; the rooms follow that camera's
    // target, as the original's follow its camera's target.
    if let Some(menu) = menu.as_deref() {
        info!(
            "level {}: the menu scene is in; no player is spawned, the view stands at {} looking at {}",
            pending.name, menu.eye, menu.target
        );
        commands.spawn((
            Transform::from_translation(menu.target),
            Visibility::default(),
            exa_world::room_view::RoomAnchor,
            exa_world::level_lifecycle::LevelEntity,
        ));
        commands.insert_resource(PendingDressing {
            since: std::time::Instant::now(),
        });
        commands.insert_resource(exa_ui::LoadingStatus {
            title: format!("Loading {}", pending.name),
            stage: "dressing characters".into(),
            fraction: COLLIDED_AT,
        });
        return;
    }
    let existing = players.iter().next().map(|(entity, _)| entity);
    if let Some((_, mut transform)) = players.into_iter().next().filter(|_| arrival.is_none()) {
        // The player survives a level change; the new level's start moves
        // it (the collision is in, so it cannot fall through). An arrival
        // moves it with its body's parts ([`apply_player_placement`]).
        transform.translation = pending.start.position + Vec3::Y * 0.2;
    }
    if let Ok(mut transform) = bodies.single_mut() {
        transform.rotation = Quat::from_rotation_y(pending.start.yaw);
    }
    let mut loader = ModelLoader {
        game: &game.0,
        cache: &mut cache,
        meshes: &mut meshes,
        materials: &mut materials,
        images: &mut images,
        bc_supported: model::bc_supported(support.as_deref()),
    };
    let started = std::time::Instant::now();
    spawn_players(
        &mut commands,
        &mut loader,
        &game,
        &pending.name,
        &pending.start,
        &options,
        existing,
        created.as_ref().and_then(|c| c.0.as_ref()),
        saved.as_deref(),
    );
    info!(
        "player spawn: {:.1} ms on the main thread",
        started.elapsed().as_secs_f64() * 1000.0
    );
}

/// The player (and an opponent with `--opponent`) and the level's placed
/// characters; the loading screen then waits for them to be dressed. On a
/// level change `existing` is the player root that survived the teardown:
/// its body, record and possessions stay, only the level's own characters
/// are new. `created` is the record the character creator committed, which
/// a new player's body, skin, hair and name come from.
#[allow(clippy::too_many_arguments)]
fn spawn_players(
    commands: &mut Commands,
    loader: &mut ModelLoader,
    game: &Game,
    name: &str,
    start: &PlayStart,
    options: &Options,
    existing: Option<Entity>,
    created: Option<&CharacterRecord>,
    saved: Option<&exa_game::save_live::SavedPlayer>,
) {
    let (position, yaw) = (start.position, start.yaw);
    let story = exa_world::start::mode(name) == Some(exa_world::start::Mode::Story);
    // A story player who skipped the creator is the creator's opening
    // record for the unknown background: its saved preset, when the user
    // folder's settings store holds one (none otherwise: the original never
    // begins a nameless character).
    let opening = (story && created.is_none() && saved.is_none() && existing.is_none())
        .then(|| {
            options
                .save_dir
                .as_deref()
                .and_then(exa_game::creator_screen::settings_store)
        })
        .flatten()
        .and_then(|store| exa_game::creator_screen::story_opening_record(&store));
    if let Some(record) = &opening {
        info!(
            "player: no character was created; the unknown background's saved preset {:?} opens",
            record.name
        );
    }
    // A loaded save's player is its record: the record the save restored
    // wins over the creator's.
    let created = saved
        .map(|saved| &saved.record)
        .or(created)
        .or(opening.as_ref());
    let races = game
        .0
        .pack(PackKind::Resource)
        .and_then(|p| p.get("races.rdb"))
        .and_then(|b| exa_formats::races::parse(b).ok())
        .unwrap_or_default();
    // The role database and the level's locale, which the brains of the
    // level's characters read.
    let resource = game.0.pack(PackKind::Resource);
    let book = resource
        .and_then(|p| p.get("charroles.rdb"))
        .and_then(|b| match exa_formats::roles::RoleDb::parse(b) {
            Ok(book) => Some(book),
            Err(e) => {
                warn!("charroles.rdb: {e}");
                None
            }
        })
        .unwrap_or_default();
    let locale = resource
        .and_then(|p| p.get("locales.rdb"))
        .and_then(|b| exa_formats::roles::locale_id(b, name))
        .unwrap_or(0);
    info!(
        "{} roles; level {name} is locale {locale}",
        book.roles.len()
    );
    // In the story a killing blow also costs red health.
    commands.insert_resource(exa_combat::StoryMode(story));
    // The player and the duellist have no record of their own yet: the
    // record the character creator starts from (a male human of average
    // physique, in the underwear), of feral level `feral` and without a
    // natural armour layer.
    let new_human = |feral: f32| {
        let human = exa_formats::races::of_character(&races, exa_character::HUMAN);
        let record = exa_formats::characters::CharacterRecord {
            feral,
            ..exa_formats::characters::CharacterRecord::reset()
        };
        CharacterStats::derive(&record, human, Spawn { story, dead: false })
    };
    // What an outfit given by its models weighs: the first painted item
    // worn as each, without skills or a shield.
    let items = exa_character::objdb_items(&game.0);
    let outfit_encumbrance = |models: &[String]| {
        let worn: Vec<_> = models
            .iter()
            .filter_map(|m| exa_formats::objdb::worn_as(&items, m)?.burden)
            .collect();
        exa_formats::encumbrance::encumbrance(&worn, None, Default::default())
    };
    let player = existing.unwrap_or_else(|| {
        commands
            .spawn((
                Transform::from_translation(position + Vec3::Y * 0.2),
                Visibility::default(),
                exa_physics::CharacterBody::default(),
                exa_game::player::Player,
                // The rooms follow the player, as the original's follow its
                // camera's target.
                exa_world::room_view::RoomAnchor,
                exa_world::room_view::RoomTracked,
            ))
            .id()
    });
    // Keep a saved/created character's skin seed, apparel and hair. Named
    // appearance overrides affect only the working copy used for this spawn.
    let mut player_record = created.cloned().unwrap_or_else(|| CharacterRecord {
        skin: exa_assets::human_skin::MIDDLE_TONE,
        physique: Physique::NEUTRAL.build,
        hair_colour: exa_formats::characters::DEFAULT_HAIR_COLOUR,
        search_seed: 1,
        ..CharacterRecord::default()
    });
    options
        .appearance
        .apply(&mut player_record, options.physique);
    if let Some(feral) = options.feral {
        player_record.feral = feral;
    }
    let clothing = options.appearance.clothes(&options.outfit);
    if saved.is_none() && !clothing.is_empty() {
        let mut data = exa_character::record::CharacterData::of_record(player_record);
        data.worn.clear();
        data.dress_models(&clothing, &items);
        player_record = data.into_record();
    }
    let player_physique = Physique::of_record(&player_record);
    let face = options.appearance.face();
    let morph = (created.is_some()
        || options.physique.is_some()
        || !clothing.is_empty()
        || player_physique != Physique::NEUTRAL
        || face != Default::default())
    .then(|| {
        let mut m = exa_assets::BodyMorph::of_model(model::BODY_MODEL, player_physique);
        m.face = face;
        m
    });
    let player_body = existing
        .is_none()
        .then(|| loader.morphed_model(PackKind::Resource, model::BODY_MODEL, morph.as_ref()))
        .flatten();
    // The duellist, without a record either, keeps the model's body.
    let duellist_body = existing
        .is_none()
        .then(|| loader.model(PackKind::Resource, model::BODY_MODEL))
        .flatten();
    if let (Some(player_body), Some(body)) = (player_body, duellist_body) {
        let human = exa_formats::races::of_character(&races, exa_character::HUMAN);
        let (player_look, player_composite) = character_skin_at(
            loader.cache.textures.settings().texture_detail,
            loader.game,
            model::BODY_MODEL,
            &player_record,
            human.map_or(0, |r| r.look),
            &player_physique,
            0x51ED_270B,
        );
        let model = exa_world::spawn_model(commands, &player_body, None);
        if let Some(style) = options.appearance.wardrobe
            && saved.is_none()
        {
            commands.entity(model).insert(style);
        }
        commands.entity(model).insert((
            Transform::from_rotation(Quat::from_rotation_y(yaw)),
            exa_anim::Animator::new("Default", "Idle"),
            exa_game::player::PlayerBody::new(yaw),
            exa_physics::body::locomotion::Locomotion::facing(yaw),
            exa_character::Outfit::default(),
            exa_assets::BodyModel(model::BODY_MODEL.into()),
            player_look,
            ChildOf(player),
        ));
        if let Some(job) = player_composite {
            commands.entity(model).insert(job);
        }
        if let Some(record) = created {
            info!(
                "player: the created character {:?} (physique {:?}, skin {:?}, hair {})",
                record.name, record.physique, record.skin, record.hair_style
            );
            commands
                .entity(model)
                .insert(Name::new(record.name.clone()));
        }
        if created.is_some() || player_record.hair_style != 0 {
            if let Some(motion) = options.appearance.motion {
                commands
                    .entity(model)
                    .insert(exa_character::hair::HairPhysics(motion));
            }
            if let Some(pigment) = options.appearance.pigment {
                commands.entity(model).insert(pigment);
            }
            commands
                .entity(model)
                .insert(exa_game::creator_view::hair_of(&player_record, human));
        }
        if !options.powers.is_empty() {
            info!("player knows powers: {:x?}", options.powers);
        }
        // A new story character is Player, Human and the unknown background
        // (Exarust has no background choice). The practice start clears the
        // player's roles and adds Unaligned, as its opponent holds; a new
        // arena career clears them and adds the company's Faction 1, as its
        // staff and teammates hold, while a two-sided match's opponents hold
        // Faction 2. Scenes no mode plays keep the practice roles.
        let roles = match exa_world::start::mode(name) {
            Some(exa_world::start::Mode::Story) => exa_ai::roles::Roles::new_character(&book, 0),
            Some(exa_world::start::Mode::Arena) => exa_ai::roles::Roles::company(&book),
            _ => exa_ai::roles::Roles::arena(&book),
        };
        // A new character is the world character database's first, id 1
        // with the world tag; a loaded save's player keeps the world number
        // its record was saved under.
        let player_id = saved
            .map(|saved| saved.record.id & exa_formats::characters::ID_MASK)
            .filter(|&number| number != 0)
            .map_or(exa_ai::brain::PLAYER_ID, exa_ai::brain::world_character_id);
        info!("player: character id {player_id:#x}");
        commands.entity(model).insert((
            roles,
            exa_ai::brain::CharacterId(player_id),
            exa_ai::brain::RatedPlayer,
        ));
        if let Some(m) = morph {
            commands.entity(model).insert(m);
        }
        let feral = player_record.feral;
        let mut stats = CharacterStats::derive(&player_record, human, Spawn { story, dead: false });
        if created.is_some() || !player_record.worn.is_empty() {
            // Both the creator and a save supply worn items. Only a save
            // has a world item database and restores the hands here.
            // A tagged id is the save's world record of that id (the
            // save's world tier is the live one after the load); an untagged
            // id is the game's template.
            let find = |id: u32| {
                if id & exa_formats::objdb::TAG_MASK != 0 {
                    saved?.items.iter().find(|item| item.id == id)
                } else {
                    items.iter().find(|item| item.id == id)
                }
            };
            let record = &player_record;
            let look = exa_world::record_look(record, find);
            stats = stats
                .with_encumbrance(exa_formats::encumbrance::of_record(record, find))
                .with_weightless(
                    exa_formats::encumbrance::WornSpecials::of_record(record, find).weightless,
                );
            info!(
                "player: the character {:?} wears {} items and holds {:?}",
                record.name,
                look.worn.len(),
                look.held.as_ref().map(|(model, _)| model.clone())
            );
            commands
                .entity(model)
                .insert(exa_character::Outfit::from_worn(&look.worn));
            if saved.is_some() {
                commands
                    .entity(model)
                    .insert(exa_items::possession::Possessions::of_record(record));
            }
            if saved.is_some()
                && options.weapon.is_none()
                && let Some((model_name, weapon)) = look.held.clone()
            {
                commands.entity(model).insert(exa_character::Wielded {
                    model: model_name,
                    weapon,
                });
            }
        }
        if story || saved.is_some() {
            // The story's player always has a record, as the original's
            // does: the creator's, or the new character's. The story's
            // experience and its script events read and write it.
            commands
                .entity(model)
                .insert(exa_character::record::CharacterData::of_record(
                    player_record.clone(),
                ));
        }
        log_encumbrance("player", &stats);
        if feral != 0.0 {
            info!(
                "player: feral {:.2}, rule bits {:#x}, most energy {:.3}",
                stats.feral, stats.rules.0, stats.max_energy
            );
        }
        let mut fighter = exa_combat::Fighter::of_stats(None, stats).with_perks(options.perks);
        if !options.perks.is_empty() {
            let names: Vec<&str> = options.perks.iter().map(|p| p.name()).collect();
            info!("player perks: {}", names.join(", "));
        }
        let mut caster = exa_game::thaum::cast::PowerCaster::new(&options.powers);
        // The original's lying spawn (the player spawn's mode 2, which its
        // character viewers take) assigns the whole state word.
        let mut flags = exa_combat::StateFlags(if options.flat_floor {
            exa_character::spawn::LYING_FLAGS
        } else {
            0
        });
        if created.is_some() {
            // The player spawn's last write loads the record's health onto
            // the body: the pools, the focus, a heal pool still owed and a
            // potion's expiry (a loaded save's wounds come back here).
            exa_game::save_live::restore_body_health(
                &player_record,
                &mut fighter,
                &mut flags,
                &mut caster.body.focus,
            );
            info!(
                "player: the record's health restored: yellow {:.5} red {:.5} of {:.5}, focus {:.5}, heal pool {:.5}, potion {:?}",
                fighter.health.yellow,
                fighter.health.red,
                fighter.health.max,
                caster.body.focus,
                fighter.health.heal_pool,
                flags
                    .has(exa_combat::StateFlags::POTION)
                    .then_some(fighter.potion_until)
            );
        }
        if let Some([yellow, red]) = options.health {
            fighter.health.yellow = yellow;
            fighter.health.red = red;
        }
        if options.undying {
            commands
                .entity(model)
                .insert(exa_game::sim_control::Undying);
        }
        if options.flat_floor {
            info!(
                "player: flat floor (state word {:#x})",
                exa_character::spawn::LYING_FLAGS
            );
        }
        commands.entity(model).insert((
            caster,
            flags,
            fighter,
            exa_physics::body::Physical {
                stats: body_stats(&stats),
                ..default()
            },
            exa_character::blood::DebugWoundTarget,
        ));
        // A lit torch, as the player carries one through the original's
        // dungeons; practice and arena take it away.
        // `--shield` / `--opponent-shield`: the shields resolved once, hung
        // on the player and every duellist (the arena's too) by
        // [`equip_debug_shields`].
        let shields = DebugShields {
            player: options
                .shield
                .as_deref()
                .and_then(|asked| debug_shield(game, &items, asked)),
            opponent: options
                .opponent_shield
                .as_deref()
                .and_then(|asked| debug_shield(game, &items, asked)),
        };
        let player_shield = shields.player.is_some();
        commands.insert_resource(shields);
        // The respawn's rebuild holds what its stripped record holds: the
        // original's spawn gives the player nothing of its own (F564).
        if exa_game::torch::spawn_carries_torch(
            name,
            player_shield,
            options.no_torch,
            start.rebuilt,
        ) {
            commands.entity(model).insert(exa_game::torch::CarriesTorch);
        }
        if let Some(w) = &options.weapon {
            commands.entity(model).insert(wielded(options, w));
        }
        // An arena level's bodies come from the scene generator
        // (`exa_game::arena_live`); `--opponent` on any other level is the
        // debug duellist, at the level's opponent start or in front of the
        // player, facing it.
        let arena = exa_game::arena_match::arena_index(name).is_some();
        let foes = if !options.opponent || arena {
            Vec::new()
        } else if start.foes.is_empty() {
            vec![exa_world::start::duel_opponent(
                name,
                exa_world::start::Start { position, yaw },
            )]
        } else {
            start.foes.clone()
        };
        // The original's practice opponent comes from an actors.rpk template
        // (read without the cache; the first practice opponent here), with
        // its practice traits, team 0x10 and three-second reaction delay.
        // Without the template, the debug duellist keeps its fixed outfit;
        // `--weapon` still picks the weapon.
        let mut actors = exa_game::prelude::ActorCache::new();
        let template = actors.template(game, "opponent01", false);
        // The template's local ids name its own items (its trousers, shirt
        // and sandals), the rest the game's.
        let own_items = actors.own_items(game, "opponent01");
        let template_item = |id: u32| exa_game::prelude::template_item(&own_items, &items, id);
        for (foe_index, foe_at) in foes.into_iter().enumerate() {
            let foe_root = commands
                .spawn((
                    Transform::from_translation(foe_at.position + Vec3::Y * 0.2),
                    Visibility::default(),
                    exa_physics::CharacterBody::default(),
                    exa_world::room_view::RoomTracked,
                    exa_world::level_lifecycle::LevelEntity,
                ))
                .id();
            let foe = exa_world::spawn_model(commands, &body, None);
            // What it holds picks its moveset once it is dressed; it stands
            // idle until the fight starts.
            let anim = exa_anim::Animator::new(exa_character::held::DEFAULT_MOVESET, "Idle");
            let mut duellist = exa_ai::Duellist::new(player);
            duellist.holds_ground = options.still_opponent;
            let practice = template.clone().map(exa_game::prelude::practice_opponent);
            // What the template wears and holds, painted as its items are.
            let look = practice
                .as_ref()
                .map(|opponent| exa_world::record_look(&opponent.record, template_item));
            let garments: Vec<exa_character::Garment> = look
                .as_ref()
                .map(|look| {
                    look.worn
                        .iter()
                        .map(|worn| exa_character::Garment {
                            model: worn.model.clone(),
                            appearance: worn.appearance,
                            hides: Some(worn.hides),
                            armour: worn.armour,
                        })
                        .collect()
                })
                .unwrap_or_default();
            let outfit: Vec<String> = if garments.is_empty() {
                ["leathjac_a", "trouser_a", "boots_b", "helm_b"]
                    .map(String::from)
                    .to_vec()
            } else {
                garments.iter().map(|g| g.model.clone()).collect()
            };
            // A career match's drawn weapon variant names an object id;
            // its model is the weapon the foe holds. `--weapon` overrides.
            let drawn = options
                .arena_weapons
                .get(foe_index)
                .copied()
                .filter(|&id| id != 0)
                .and_then(|id| items.iter().find(|item| item.id == id))
                .map(|item| item.model.clone())
                .filter(|model| !model.is_empty());
            let weapon = options
                .weapon
                .clone()
                .or(drawn)
                .or_else(|| Some(look.as_ref()?.held.as_ref()?.0.clone()))
                .unwrap_or_else(|| "ub05ssworda".into());
            // `--undead-opponent`: the story's body rules, under which a
            // living human may rise again.
            let undead = options.undead_opponent.is_some();
            let stats = match &practice {
                // A feral record loses the may-rise rule under any rules, so
                // the undead flag derives the stats of the creator's new
                // human (not feral) instead of the template's.
                _ if undead => CharacterStats::derive(
                    &CharacterRecord::reset(),
                    exa_formats::races::of_character(&races, exa_character::HUMAN),
                    Spawn {
                        story: true,
                        dead: false,
                    },
                ),
                Some(opponent) => {
                    let race = exa_formats::races::of_character(&races, opponent.record.race);
                    // `--opponent-feral` overrides the template's feral level.
                    let record = CharacterRecord {
                        feral: options.opponent_feral.unwrap_or(opponent.record.feral),
                        ..opponent.record.clone()
                    };
                    CharacterStats::derive(
                        &record,
                        race,
                        Spawn {
                            story: false,
                            dead: false,
                        },
                    )
                }
                // `--opponent-feral`: a feral character's stats.
                None => new_human(options.opponent_feral.unwrap_or(0.0)),
            }
            .with_encumbrance(match &practice {
                // The record's own worn items, as the original weighs them.
                Some(opponent) => {
                    exa_formats::encumbrance::of_record(&opponent.record, template_item)
                }
                None => outfit_encumbrance(&outfit),
            });
            if undead {
                info!(
                    "undead opponent: rules {:#x} (may rise {}), red {:.3}",
                    stats.rules.0,
                    stats
                        .rules
                        .has(exa_formats::character_stats::BodyRules::MAY_RISE),
                    stats.red
                );
            }
            log_encumbrance("duellist", &stats);
            if options.opponent_feral.is_some() {
                info!(
                    "duellist: feral {:.2}, rule bits {:#x}",
                    stats.feral, stats.rules.0
                );
            }
            if let Some(opponent) = &practice {
                duellist.reaction_ms = opponent.reaction_ms;
            }
            let duel_record = practice.as_ref().map_or_else(
                || CharacterRecord {
                    skin: exa_assets::human_skin::MIDDLE_TONE,
                    search_seed: 2,
                    ..CharacterRecord::default()
                },
                |opponent| opponent.record.clone(),
            );
            let (duel_look, duel_composite) = character_skin_at(
                loader.cache.textures.settings().texture_detail,
                loader.game,
                model::BODY_MODEL,
                &duel_record,
                exa_formats::races::of_character(&races, exa_character::HUMAN)
                    .map_or(0, |r| r.look),
                &Physique::of_record(&duel_record),
                0x2F1D_3B57,
            );
            commands.entity(foe).insert((
                // `--opponent-turn`: the duellist starts turned away by that
                // many degrees.
                Transform::from_rotation(Quat::from_rotation_y(
                    foe_at.yaw + options.opponent_turn.to_radians(),
                )),
                anim,
                exa_character::held::Hands::default(),
                if garments.is_empty() {
                    exa_character::Outfit::of_models(&outfit)
                } else {
                    exa_character::Outfit(garments)
                },
                exa_character::Wielded::model(weapon),
                exa_assets::BodyModel(model::BODY_MODEL.into()),
                duel_look,
                exa_combat::Fighter::of_stats(None, stats),
                exa_physics::body::Physical {
                    stats: body_stats(&stats),
                    ..default()
                },
                // The arena's Unaligned role, team 0x10.
                exa_ai::roles::Roles::arena(&book),
                duellist,
                DebugDuellist,
                ChildOf(foe_root),
            ));
            if let Some(job) = duel_composite {
                commands.entity(foe).insert(job);
            }
            // `--opponent-brain`: the brain a level's physical character
            // carries beside its duellist, from the duel record.
            if options.opponent_brain {
                let mut roll = 0x2F1D_3B57;
                // `--opponent-race`: the brain is made from another race
                // byte, so it installs that race's sense.
                let brain_record = CharacterRecord {
                    race: options.opponent_race.unwrap_or(duel_record.race),
                    ..duel_record.clone()
                };
                commands.entity(foe).insert((
                    exa_ai::roles::Relations::default(),
                    exa_ai::brain::Npc::of_record(&brain_record, &mut roll),
                    exa_ai::brain::CharacterId(duel_record.id),
                    exa_ai::Mind::new(0.0),
                ));
            }
            if let Some(options) = practice.as_ref() {
                insert_duel_powers(commands, foe, &options.record, &Default::default());
            }
            // `--opponent-powers`: the duellist knows these powers.
            if !options.opponent_powers.is_empty() {
                info!(
                    "duellist {foe:?} knows powers: {:x?}",
                    options.opponent_powers
                );
                commands.entity(foe).insert((
                    exa_game::thaum::cast::PowerCaster::new(&options.opponent_powers),
                    exa_ai::DuelPowers::default(),
                ));
            }
        }
    }
    // `--corpse`: dead humans of a new record, as a level places its dead.
    let corpses: Vec<exa_world::PlacedCharacter> = options
        .corpses
        .iter()
        .map(|&at| exa_world::PlacedCharacter {
            name: "corpse".into(),
            position: Vec3::from_array(at),
            yaw: 0.0,
            dead: true,
            race: 0,
            female: false,
            worn: Vec::new(),
            held: None,
            hands: [const { None }; exa_formats::characters::HANDS],
            record: exa_formats::characters::CharacterRecord::reset(),
            encumbrance: 0.0,
            specials: Default::default(),
            pose: exa_formats::characters::SavedPose::None,
            motion: None,
            ai_home: None,
            powers: Vec::new(),
            fall: true,
        })
        .collect();
    let placing = Placing {
        races: &races,
        book: &book,
        player,
        story,
    };
    spawn_placed_characters(commands, loader, &placing, &corpses, None);
    // `--spawn-race`: living characters of a race, from the first actor
    // template of that race (a fresh record of the race without one).
    if !options.spawn_races.is_empty() {
        let actors = exa_game::prelude::ActorTemplates::load(game);
        let next_id = start
            .characters
            .iter()
            .map(|c| c.record.id & exa_formats::characters::ID_MASK)
            .max()
            .unwrap_or(0)
            + 1;
        let spawned: Vec<exa_world::PlacedCharacter> = options
            .spawn_races
            .iter()
            .enumerate()
            .map(|(k, &(race, at))| {
                let (template, mut record, own) = match actors.first_of_race(race) {
                    Some((name, record, own)) => (name.to_string(), record.clone(), own.to_vec()),
                    None => match level_record_of_race(game, race) {
                        Some((level, record)) => (level, record, Vec::new()),
                        None => {
                            let mut record = exa_formats::characters::CharacterRecord::reset();
                            record.set_profession(u32::from(race) << 8);
                            ("a fresh record".to_string(), record, Vec::new())
                        }
                    },
                };
                record.id = next_id + k as u32;
                let find = |id: u32| exa_game::prelude::template_item(&own, &items, id);
                let look = exa_world::record_look(&record, find);
                info!(
                    "spawn race {race}: {template} ({}) at {at:?}, record {:#x}",
                    record.name, record.id
                );
                exa_world::PlacedCharacter {
                    name: record.name.clone(),
                    position: Vec3::from_array(at),
                    yaw: 0.0,
                    dead: false,
                    race: record.race,
                    female: record.female,
                    worn: look.worn,
                    held: look.held,
                    hands: look.hands,
                    encumbrance: exa_formats::encumbrance::of_record(&record, find),
                    specials: exa_formats::encumbrance::WornSpecials::of_record(&record, find),
                    record,
                    pose: exa_formats::characters::SavedPose::None,
                    motion: None,
                    ai_home: None,
                    powers: Vec::new(),
                    fall: false,
                }
            })
            .collect();
        spawn_placed_characters(commands, loader, &placing, &spawned, None);
    }
    // `--fire`: fires standing in the level (a debug tool for the fires'
    // body contacts and burns).
    for &(at, size) in &options.fires {
        let node = commands
            .spawn((
                Transform::from_translation(Vec3::from(at)),
                Visibility::default(),
            ))
            .id();
        exa_world::fire::spawn_fire(commands, node, size);
        info!("--fire: a fire of size {size} stands at {at:?} m");
    }
    // A new story's companion: the unknown background (a new character's
    // here) starts with Derrin in the first level, where the story start's
    // companion step places him.
    if story && existing.is_none() && saved.is_none() && name.eq_ignore_ascii_case(STORY_LEVEL) {
        // The template's record has no id of its own; the companion takes
        // the one after the level's records [guess: the original mints a
        // new id for a character made from a template].
        let next_id = start
            .characters
            .iter()
            .map(|c| c.record.id & exa_formats::characters::ID_MASK)
            .max()
            .unwrap_or(0)
            + 1;
        // A story start empties the world character database and adds the
        // new character under id 1.
        commands.insert_resource(exa_game::world_characters::WorldCharacters::new_story());
        let companion: Vec<_> = story_companion(game, &items, next_id).into_iter().collect();
        for c in &companion {
            info!(
                "story companion {} (record {:#x}) at {:?}",
                c.name, c.record.id, c.position
            );
        }
        spawn_placed_characters(commands, loader, &placing, &companion, None);
    }
    let (spawned, missing) =
        spawn_placed_characters(commands, loader, &placing, &start.characters, None);
    // The re-attach pass: each carried follower joins the new scene with
    // the roles it held (so its brain follows again) and its carried
    // health; an id one of the level's characters holds moves past them.
    let mut taken: Vec<u32> = start
        .characters
        .iter()
        .map(|c| c.record.id & exa_formats::characters::ID_MASK)
        .collect();
    for traveller in &start.arrivals {
        let mut placed = traveller.placed.clone();
        placed.record.id = exa_game::follower_travel::arrival_id(placed.record.id, &taken);
        taken.push(placed.record.id & exa_formats::characters::ID_MASK);
        // The re-attach stores the destination's id as the follower's
        // level, on its record and in the world character database.
        placed.record.locale = locale;
        let arrived = placed.record.clone();
        commands.queue(move |world: &mut World| {
            if let Some(mut store) =
                world.get_resource_mut::<exa_game::world_characters::WorldCharacters>()
            {
                let mut record = arrived;
                let level = record.locale;
                store.arrive(&mut record, level);
            }
        });
        let mut built = Vec::new();
        spawn_placed_characters(
            commands,
            loader,
            &placing,
            std::slice::from_ref(&placed),
            Some(&mut built),
        );
        for entity in built {
            commands.entity(entity).insert((
                traveller.roles.clone(),
                exa_game::follower_travel::ArrivedFollower,
            ));
            info!(
                "Migration: {} (record {:#x}) placed at {} facing {:.3}",
                placed.name, placed.record.id, placed.position, placed.yaw
            );
        }
    }
    commands.insert_resource(exa_ai::brain::RoleDatabase {
        book,
        locale,
        registry: exa_ai::activity::IdleRegistry::shipped(),
    });
    info!("level {name}: {spawned} characters placed, {missing} without a body");
    // The loading screen stays until everyone is dressed: the first frame
    // drawn with the 3D camera must already have every skinned garment.
    commands.insert_resource(PendingDressing {
        since: std::time::Instant::now(),
    });
    commands.insert_resource(exa_ui::LoadingStatus {
        title: format!("Loading {name}"),
        stage: "dressing characters".into(),
        fraction: COLLIDED_AT,
    });
}

/// The level a new story starts in.
const STORY_LEVEL: &str = "exanima01";

/// The story levels `--spawn-race` looks through for a record of a race no
/// actor template has.
const SPAWN_RACE_LEVELS: [&str; 10] = [
    "exanima01",
    "exanima02",
    "exanima03",
    "exanima04",
    "exanima05",
    "exanima06",
    "exanima07",
    "exanima08",
    "exanima66",
    "exanima67",
];

/// The first record of race byte `race` a shipped story level keeps (the
/// level's name with it), for `--spawn-race` (a debug tool). The record's
/// level-local item ids are not resolved.
fn level_record_of_race(
    game: &Game,
    race: u8,
) -> Option<(String, exa_formats::characters::CharacterRecord)> {
    let resource = game.0.pack(PackKind::Resource)?;
    SPAWN_RACE_LEVELS.iter().find_map(|level| {
        let bytes = resource.get(&format!("{level}.rfc"))?;
        let section = exa_formats::chunk::rfc_chunks(bytes)
            .ok()?
            .flatten()
            .find(|c| c.tag == exa_formats::characters::CHARACTERS)?;
        let characters = exa_formats::characters::LevelCharacters::parse(section.data).ok()?;
        characters
            .records
            .into_iter()
            .find(|r| r.race == race)
            .map(|r| (level.to_string(), r))
    })
}

/// The unknown background's story companion as a placed character: its
/// actor template's record under character id `id`, dressed from the game's items, at the story
/// start's companion position (cm) and facing (degrees; taken as the
/// placement's yaw [guess: the facing's sign matches the records' yaw]).
fn story_companion(
    game: &Game,
    items: &[exa_formats::objdb::Item],
    id: u32,
) -> Option<exa_world::PlacedCharacter> {
    let companion =
        exa_game::flow::story_start(exa_game::flow::Background::Unknown, 1.0).companion?;
    let mut actors = exa_game::prelude::ActorCache::new();
    let mut record = actors.template(game, companion.template, false)?;
    record.id = id;
    let find = |id: u32| {
        items
            .iter()
            .find(|item| item.id == id & exa_formats::characters::ID_MASK)
    };
    let look = exa_world::record_look(&record, find);
    Some(exa_world::PlacedCharacter {
        name: record.name.clone(),
        position: companion.position * 0.01,
        // The spawn record's facing word is radians and the story start
        // passes -90 unconverted, so the companion faces -90 rad.
        yaw: companion.facing,
        dead: false,
        race: record.race,
        female: record.female,
        worn: look.worn,
        held: look.held,
        hands: look.hands,
        encumbrance: exa_formats::encumbrance::of_record(&record, find),
        specials: exa_formats::encumbrance::WornSpecials::of_record(&record, find),
        record,
        pose: exa_formats::characters::SavedPose::None,
        motion: None,
        ai_home: None,
        powers: Vec::new(),
        fall: false,
    })
}

/// Gives a duellist its record's powers: a caster the combat state may
/// cast through, with the record's techniques and persistent slots. A
/// record without a known power casts nothing.
fn insert_duel_powers(
    commands: &mut Commands,
    fighter: Entity,
    record: &exa_formats::characters::CharacterRecord,
    specials: &exa_formats::encumbrance::WornSpecials,
) {
    let Some(mut caster) = exa_game::thaum::cast::PowerCaster::of_character(record) else {
        return;
    };
    caster.apply_worn(specials);
    if caster.known.is_empty() {
        return;
    }
    info!(
        "duellist {fighter:?} knows powers: {:x?}, techniques {:#x}, {} persistent slots",
        caster.known.iter().map(|p| p.id).collect::<Vec<_>>(),
        caster.body.techniques,
        caster.body.slots
    );
    commands
        .entity(fighter)
        .insert((caster, exa_ai::DuelPowers::default()));
}

/// Logs what `who` wears weighs and what that slows.
fn log_encumbrance(who: &str, stats: &CharacterStats) {
    let enc = stats.encumbrance;
    info!(
        "{who}: encumbrance {enc:.3}, run blend at most {:.3}, step reach {:.3} m",
        exa_formats::encumbrance::run_cap(enc, false),
        stats.step_reach(enc)
    );
}

/// Moves the surviving player to a flow placement once a level change has
/// finished loading. The placement's position is already in metres (the flow
/// gives centimetres and [`exa_game::level_change::PlayerPlacement`] converts
/// them). The player entity keeps its record and possessions; only its root
/// and body frame move. The original's placement on a loaded level probes
/// the floor with the line cast from 100 cm over the placement, 300 cm down,
/// and stands the body over the hit
/// ([`exa_game::save_level::landing_feet`]).
///
/// The player's root and body are simulation data: behind the bridge a
/// frame write to their transforms is replaced by the simulation's newer
/// copy, so the move is also posted to the next fixed step
/// ([`place_player_in_step`]), which moves the root, turns the body and
/// puts the body living at the placement. Without it a loaded save's
/// player stayed at the level's start in the simulation while the frame
/// drew it at the saved place, and fell to its death there.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn apply_player_placement(
    mut commands: Commands,
    mut fixed: ResMut<exa_physics::sim_app::FixedCommands>,
    placement: Option<Res<exa_game::level_change::PlayerPlacement>>,
    nudge: Option<Res<exa_game::level_change::NudgeOutOfExits>>,
    exits: Option<Res<exa_game::zone_scripts::ExitVolumes>>,
    frame_physics: Res<exa_physics::collision_share::FramePhysics>,
    loading: Option<Res<exa_ui::LoadingStatus>>,
    (arrival, level_pending): (Option<Res<ArrivalPlacement>>, Option<Res<PendingLevel>>),
    (collision_pending, settle, frame): (
        Option<Res<PendingCollision>>,
        Option<Res<exa_game::level_change::PlacedSettle>>,
        Option<Res<exa_game::level_change::PlacedFrame>>,
    ),
    mut players: Query<(Entity, &mut Transform), With<exa_game::player::Player>>,
    mut bodies: Query<
        &mut Transform,
        (
            With<exa_game::player::PlayerBody>,
            Without<exa_game::player::Player>,
        ),
    >,
) {
    // An arrival waits for the collision only; any other placement for
    // the whole load.
    let waits = if arrival.is_some() {
        level_pending.is_some() || collision_pending.is_some()
    } else {
        loading.is_some()
    };
    if waits {
        return;
    }
    let Some(placement) = placement else {
        return;
    };
    if players.is_empty() {
        // A new player (a loaded save's) is still being spawned.
        return;
    }
    // The story continue's nudge out of a level exit comes before the
    // floor: the original moves the player, then stands it on the ground.
    let mut position = placement.position;
    let mut nudged = None;
    if nudge.is_some() {
        commands.remove_resource::<exa_game::level_change::NudgeOutOfExits>();
        let listed = exits.as_ref().map_or(&[][..], |exits| exits.0.as_slice());
        match exa_game::level_change::nudge_out_of_exits(position, listed) {
            Some((moved, volume, nudge)) => {
                info!(
                    "level placement: the continued player at {position} stands in exit {} \
                     (level {:?}); nudged {:.1} cm along its axis {} to {moved}",
                    volume.name, volume.destination, nudge.distance, nudge.axis
                );
                position = moved;
                nudged = Some(moved);
            }
            None => info!(
                "level placement: the continued player at {position} stands in none of the \
                 level's {} exits; no nudge",
                listed.len()
            ),
        }
    }
    // A caller that wrote its frame's height puts the pelvis by its rule
    // at the frame. A door's arrival is the save landing: the probed floor,
    // the body's state reset and the pelvis at the landing's own target
    // word and lift over the floor (resolved in the step). Any other
    // placement lands on the probed feet, the pelvis at the pose's target
    // over them.
    let landing = frame.is_none() && arrival.is_some();
    let (at, height) = match frame.as_deref() {
        Some(&exa_game::level_change::PlacedFrame(height)) => {
            info!(
                "level placement: the player placed at {position} by its frame ({height:?}); no floor probe"
            );
            (position, height)
        }
        None if landing => {
            let at = exa_game::save_level::landing_floor(position, |from, dir, reach| {
                frame_physics.0.line_cast(from, dir, reach)
            });
            info!(
                "level placement: the arriving player placed at {position} lands on the floor at {at} (the save landing)"
            );
            (at, exa_game::limp::FrameHeight::Over(0.0))
        }
        None => {
            let at = exa_game::save_level::landing_feet(position, |from, dir, reach| {
                frame_physics.0.line_cast(from, dir, reach)
            });
            info!(
                "level placement: the player placed at {position} stands at {at} (the line cast's floor)"
            );
            (at, exa_game::limp::FrameHeight::Target(0.0))
        }
    };
    let mut by = Vec3::ZERO;
    for (_, mut transform) in &mut players {
        by = at - transform.translation;
        transform.translation = at;
    }
    if let Ok(mut transform) = bodies.single_mut() {
        transform.rotation = Quat::from_rotation_y(placement.yaw);
    }
    // The story respawn's settling goes with its placement.
    let settle = settle.map_or(0, |settle| settle.0);
    fixed.run(
        place_player_in_step,
        (at, by, placement.yaw, settle, height, landing, nudged),
    );
    commands.insert_resource(PlacedTrace(1200));
    commands.remove_resource::<exa_game::level_change::PlayerPlacement>();
    commands.remove_resource::<exa_game::level_change::PlacedSettle>();
    commands.remove_resource::<exa_game::level_change::PlacedFrame>();
    commands.remove_resource::<ArrivalPlacement>();
}

/// Frames left to log the placed player's root and pelvis.
#[derive(Resource)]
struct PlacedTrace(u32);

/// Logs, for a few frames after a placement, where the player's root and
/// its body's pelvis are as the frame sees them.
fn trace_placed_player(
    mut commands: Commands,
    trace: Option<ResMut<PlacedTrace>>,
    roots: Query<&Transform, With<exa_game::player::Player>>,
    bodies: Query<&exa_physics::body::Ragdoll, With<exa_game::player::PlayerBody>>,
) {
    let Some(mut trace) = trace else {
        return;
    };
    if trace.0 == 0 {
        commands.remove_resource::<PlacedTrace>();
        return;
    }
    if trace.0 % 20 == 0 && trace.0 < 900 {
        let pelvis = bodies.iter().next().and_then(|body| {
            body.parts
                .iter()
                .find(|p| p.parent.is_none())
                .map(|p| Vec3::from(p.transform().translation))
        });
        info!(
            "level placement: after the placement the root is at {:?}, the pelvis at {pelvis:?}",
            roots.iter().next().map(|t| t.translation)
        );
    }
    trace.0 -= 1;
}

/// The level placement on the simulation's side: the player's root goes to
/// `at` (`by` is its offset as the frame saw it, for the log), its body
/// turns to `yaw`, and the body is put living there
/// ([`exa_game::limp::LivingPlacement`], run later in the same step): its
/// current clip sampled afresh and the pelvis put by `height` over `at`.
/// A door's arrival (`landing`) is the original's save landing: the body's
/// stance clip starts again with no blend or capture, its tone is full,
/// its condition word, flags and locomotion flags are cleared
/// ([`exa_game::save_level::landing_resets`]), and the pelvis goes to the
/// landing's target word 108.18 − 11.1 × the record's height plus 13 cm in
/// combat mode or 5 cm (`height` is replaced by
/// [`exa_game::save_level::landing_height`]). Other placements without a
/// frame stand at the pose's pelvis target over the probed feet; the
/// practice fights and the respawn at its portal write their own frame
/// heights. Its held
/// items are re-placed unless it settles. A `settle` over zero gives the
/// body the settling state for that many ticks (the story respawn's, after
/// its placement).
///
/// The story continue's exit nudge (`nudged`, the moved point) is the
/// original's own placement instead: the point taken to the navigation
/// grid's nearest walkable point, the root put there, and the body placed
/// on the ground by the leg snap in its static mode
/// ([`exa_game::limp::GroundPlacement`] with `statics`: the Height Query
/// sweeps the sectors' static meshes only), the frame keeping the
/// placement's yaw. Without a grid the probed feet `at` stand in for the
/// walkable point.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn place_player_in_step(
    In((at, by, yaw, settle, height, landing, nudged)): In<(
        Vec3,
        Vec3,
        f32,
        i32,
        exa_game::limp::FrameHeight,
        bool,
        Option<Vec3>,
    )>,
    mut roots: Query<
        (&mut Transform, Option<&mut exa_physics::CharacterBody>),
        (
            With<exa_game::player::Player>,
            Without<exa_game::player::PlayerBody>,
        ),
    >,
    mut bodies: Query<
        (
            Entity,
            &mut Transform,
            Option<&mut exa_physics::body::Ragdoll>,
        ),
        (
            With<exa_game::player::PlayerBody>,
            Without<exa_game::player::Player>,
        ),
    >,
    mut landed: Query<
        (
            &exa_game::player::PlayerBody,
            Option<&exa_combat::Fighter>,
            Option<&mut exa_anim::Animator>,
            Option<&exa_combat::stance::Stance>,
            Option<&mut exa_combat::Condition>,
            Option<&mut exa_combat::StateFlags>,
            Option<&mut exa_physics::body::locomotion::Locomotion>,
        ),
        Without<exa_game::player::Player>,
    >,
    physics: Option<Res<exa_physics::Physics>>,
    nav: Option<Res<exa_world::nav::NavGrid>>,
    mut commands: Commands,
) {
    // The nudge's walkable point, where the root and the frame go.
    let at = match nudged {
        Some(moved) => {
            let to = nav
                .as_deref()
                .map_or(at, |g| exa_world::nav::nearest_walkable(g, moved));
            info!(
                "level placement: the nudged point {moved} goes to the nearest walkable {to} (grid {})",
                nav.is_some()
            );
            to
        }
        None => at,
    };
    if let Some(physics) = physics.as_deref() {
        info!(
            "level placement: the simulation's floor under {at}: {:?}",
            physics.line_cast(at + Vec3::Y, Vec3::NEG_Y, 3.0)
        );
    }
    let mut was = None;
    for (mut root, capsule) in &mut roots {
        was = Some(root.translation);
        root.translation = at;
        // The last tick's follow and ground were measured where the body
        // stood: left, the next step would carry the character back there.
        if let Some(mut capsule) = capsule {
            capsule.follow = None;
            capsule.ground = None;
            capsule.vertical_velocity = 0.0;
        }
    }
    // The parts' lowest point, for the log: where the body stood.
    let lowest = |ragdoll: &exa_physics::body::Ragdoll| {
        ragdoll
            .parts
            .iter()
            .map(|p| p.transform().translation.y)
            .fold(f32::INFINITY, f32::min)
    };
    for (entity, mut transform, mut ragdoll) in &mut bodies {
        transform.rotation = Quat::from_rotation_y(yaw);
        let mut height = height;
        if landing
            && let Ok((body, fighter, anim, stance, condition, flags, request)) =
                landed.get_mut(entity)
        {
            exa_game::save_level::landing_resets(
                anim.map(|a| a.into_inner()),
                stance.copied().unwrap_or_default(),
                condition.map(|c| c.into_inner()),
                flags.map(|f| f.into_inner()),
                request.map(|r| r.into_inner()),
                ragdoll.as_deref_mut(),
            );
            let record_height = fighter.map_or(0.0, |f| f.stats.height);
            height = exa_game::save_level::landing_height(record_height, body.combat);
            info!(
                "level placement: the save landing resets the body and puts its pelvis {height:?} over the floor (height {record_height}, combat {})",
                body.combat
            );
        }
        // The original puts the living body at its frame: the clip
        // sampled afresh, the pelvis by the frame's height rule, facing the
        // placement's yaw, its held items put back in its hands (not after
        // the story respawn's settling placement, which the original does
        // not re-place).
        if let (Some(ragdoll), Some(_)) = (ragdoll.as_ref(), nudged) {
            info!(
                "level placement: the nudged body's lowest part at {:.2} m is placed on the ground over the static meshes (root was {was:?} in the simulation)",
                lowest(ragdoll)
            );
            commands
                .entity(entity)
                .insert(exa_game::limp::GroundPlacement {
                    floor: at.y,
                    yaw: Some(yaw),
                    held: false,
                    statics: true,
                    at: Some(at),
                });
        } else if let Some(ragdoll) = ragdoll.as_ref() {
            info!(
                "level placement: the body's lowest part at {:.2} m is put living at the placement (root was {was:?} in the simulation)",
                lowest(ragdoll)
            );
            let mut placement = exa_game::limp::LivingPlacement::at(at, yaw, height);
            placement.replace_held = settle == 0;
            commands.entity(entity).insert(placement);
        }
        if settle > 0 {
            match ragdoll.as_mut() {
                Some(ragdoll) => {
                    ragdoll.settle_for(settle);
                    info!("level placement: the placed body settles for {settle} ticks");
                }
                None => warn!(
                    "level placement: no simulated body yet; the {settle} ticks of settling are lost"
                ),
            }
        }
    }
    info!(
        "level placement: the simulation's player root at {at} (moved by {by} as the frame saw it)"
    );
}

/// Frames after a level is in before `--level-change` counts it again, so
/// the GI, the textures and the settling bodies have taken their memory.
const CENSUS_SETTLE_FRAMES: u32 = 120;

/// What a level holds, for the `--level-change` leak check.
#[derive(SystemParam)]
struct LevelCensus<'w, 's> {
    entities: Query<'w, 's, Entity>,
    level: Query<'w, 's, (), With<exa_world::level_lifecycle::LevelEntity>>,
    players: Query<'w, 's, (), With<exa_game::player::Player>>,
    physics: Option<Res<'w, exa_physics::collision_share::FramePhysics>>,
    meshes: Res<'w, Assets<Mesh>>,
    images: Res<'w, Assets<Image>>,
    materials: Res<'w, Assets<exa_render::material::ExaMaterial>>,
}

impl LevelCensus<'_, '_> {
    fn log(&self, level: &str, when: &str) {
        let (bodies, colliders) = self.physics.as_ref().map_or((0, 0), |physics| {
            (physics.body_count(), physics.collider_count())
        });
        info!(
            "level census: {level} {when}: entities {}, level roots {}, players {}, \
             physics bodies {bodies}, colliders {colliders}, meshes {}, images {}, materials {}",
            self.entities.iter().count(),
            self.level.iter().count(),
            self.players.iter().count(),
            self.meshes.len(),
            self.images.len(),
            self.materials.len(),
        );
    }
}

/// `--level-change level@frame,...`: unattended in-process level changes
/// at frames after the first load (frames behind the loading screen do not
/// count). Each level is counted when it is in and again
/// [`CENSUS_SETTLE_FRAMES`] later, and once more just before it is left, so
/// a run that comes back to a level shows whether the change leaks. A level
/// written `reset:level` changes behind a world reset.
#[allow(clippy::too_many_arguments)]
fn scripted_level_changes(
    options: Res<Options>,
    view: Res<View>,
    loading: Option<Res<exa_ui::LoadingStatus>>,
    census: LevelCensus,
    mut frames: Local<u32>,
    mut since_load: Local<Option<u32>>,
    mut changes: MessageWriter<exa_world::level_lifecycle::LevelChangeRequest>,
    mut resets: MessageWriter<exa_world::level_lifecycle::WorldReset>,
) {
    let level = match &*view {
        View::Play(name) | View::Level(name) => name.as_str(),
        _ => return,
    };
    if loading.is_some() {
        *since_load = None;
        return;
    }
    let settled = since_load.get_or_insert(0);
    if *settled == 0 {
        census.log(level, "loaded");
    }
    *settled += 1;
    if *settled == CENSUS_SETTLE_FRAMES {
        census.log(level, "settled");
    }
    *frames += 1;
    for (next, at) in &options.level_changes {
        if *frames == *at {
            census.log(level, "left");
            // `reset:` makes it a world reset's change (a session start, a
            // save load, an arena round), not a door's.
            let (reset, next) = match next.strip_prefix("reset:") {
                Some(next) => (true, next),
                None => (false, next.as_str()),
            };
            info!("level change: {level} -> {next} at frame {at} (world reset {reset})");
            if reset {
                resets.write(exa_world::level_lifecycle::WorldReset);
            }
            changes.write(exa_world::level_lifecycle::LevelChangeRequest::change(
                next.to_string(),
                0,
            ));
        }
    }
}

/// Play mode waiting for its characters to be dressed, behind the loading
/// screen.
#[derive(Resource)]
struct PendingDressing {
    since: std::time::Instant,
}

/// Moves play mode's loading on to the lighting once every body is dressed.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
fn finish_dressing(
    mut commands: Commands,
    pending: Res<PendingDressing>,
    gi: Res<exa_world::gi_volume::GiSettings>,
    mut status: Option<ResMut<exa_ui::LoadingStatus>>,
    outfits: Query<(), With<exa_character::Outfit>>,
    undressed: Query<(), (With<exa_character::Outfit>, Without<exa_character::Dressed>)>,
    trees: Query<(), With<exa_game::limp::PendingLimbTrees>>,
    unbuilt: Query<
        (),
        (
            Without<exa_physics::body::Ragdoll>,
            Or<(
                With<exa_physics::body::Physical>,
                With<exa_physics::body::PlacedCorpse>,
            )>,
        ),
    >,
    options: Res<Options>,
    arena: Option<Res<exa_game::arena_live::ArenaScene>>,
    mut stood_frames: Local<u32>,
) {
    let (total, left) = (outfits.iter().count(), undressed.iter().count());
    // An arena match the player enters stands its first round behind the
    // loading screen: the load waits until it is stood and two frames more,
    // in which the scene generator reads its spawn commands and their
    // bodies appear (and are counted above). Game time stands still
    // meanwhile, so the wait in frames changes no tick.
    let standing = match arena.as_ref() {
        Some(scene) if scene.player_entry.is_some() => {
            if scene.placed {
                *stood_frames += 1;
            } else {
                *stood_frames = 0;
            }
            *stood_frames <= 2
        }
        _ => false,
    };
    if standing && stage_waits(pending.since, &options) {
        return;
    }
    // The bodies' limb trees are built on worker threads; the load waits for
    // them too, so the level's first tick does not depend on when a thread
    // finished one (a tree installed a tick later changes the limbs'
    // contacts from that tick on).
    // A placed body or corpse still waiting for its physical body counts
    // too: its build would otherwise land on a later frame, a varying tick.
    let building = trees.iter().count() + unbuilt.iter().count();
    if (left > 0 || building > 0) && stage_waits(pending.since, &options) {
        if let Some(status) = status.as_mut() {
            let dressed = (total - left) as f32 / total.max(1) as f32;
            status.fraction = COLLIDED_AT + (DRESSED_AT - COLLIDED_AT) * dressed;
        }
        return;
    }
    if left > 0 {
        warn!("{left} characters still undressed after {STAGE_TIMEOUT:?}; starting anyway");
    }
    if building > 0 {
        warn!(
            "{building} bodies or their limb trees still building after {STAGE_TIMEOUT:?}; starting anyway"
        );
    }
    debug!("dressing stage done: {total} outfits, {left} undressed, {building} building");
    commands.remove_resource::<PendingDressing>();
    begin_lighting(&mut commands, &gi, DRESSED_AT);
}

/// The loading screen waiting for the level's GI: the block around the
/// camera built and its warm-up run, so the first frame shown is lit as
/// the original's is after its load. `from` is where the bar stands.
#[derive(Resource)]
struct PendingLighting {
    since: std::time::Instant,
    from: f32,
}

/// Waits for the lighting, or ends the load when there is no GI to wait
/// for (`--no-gi`).
fn begin_lighting(commands: &mut Commands, gi: &exa_world::gi_volume::GiSettings, from: f32) {
    if !gi.enabled {
        commands.remove_resource::<exa_ui::LoadingStatus>();
        return;
    }
    // The camera is where the game starts: the block goes around it.
    commands.insert_resource(exa_world::gi_volume::GiRefocus);
    commands.insert_resource(PendingLighting {
        since: std::time::Instant::now(),
        from,
    });
}

/// Ends the load once the GI block around the camera is built and warmed
/// up: the loading screen goes and the game's view shows.
fn finish_lighting(
    mut commands: Commands,
    pending: Res<PendingLighting>,
    state: Res<exa_world::gi_volume::GiState>,
    requested: Option<Res<exa_world::gi_volume::PendingGi>>,
    warm_up: Res<exa_render::gi::GiWarmUp>,
    mut status: Option<ResMut<exa_ui::LoadingStatus>>,
) {
    use exa_world::gi_volume::GiState;
    // How far the lighting is: the fires settle, the block is built, then
    // the warm-up runs (most of the wait).
    let lit = match *state {
        // No level asked for GI: nothing to wait for.
        GiState::Off if requested.is_none() => 1.0,
        GiState::Off | GiState::Settling => 0.0,
        GiState::Building => 0.1,
        GiState::Built => 0.1 + 0.9 * warm_up.progress(),
    };
    if lit < 1.0 && pending.since.elapsed() < STAGE_TIMEOUT {
        if let Some(status) = status.as_mut() {
            status.stage = "lighting".into();
            status.fraction = pending.from + (1.0 - pending.from) * lit;
        }
        return;
    }
    if lit < 1.0 {
        warn!("GI still not lit after {STAGE_TIMEOUT:?}; starting anyway");
    }
    commands.remove_resource::<PendingLighting>();
    commands.remove_resource::<exa_ui::LoadingStatus>();
}

/// The free-fly camera, on real time: it keeps moving while the
/// simulation is paused or slowed.
fn fly_camera(
    options: Res<Options>,
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    mut q: Query<(&mut Transform, &mut FlyCamera)>,
) {
    // An unattended screenshot keeps its camera: the window takes the
    // focus when it opens, and typing elsewhere would steer it.
    if options.screenshot.is_some() {
        return;
    }
    let Ok((mut t, mut cam)) = q.single_mut() else {
        return;
    };
    if buttons.pressed(MouseButton::Right) {
        cam.yaw -= motion.delta.x * 0.003;
        cam.pitch = (cam.pitch - motion.delta.y * 0.003).clamp(-1.54, 1.54);
    }
    t.rotation = Quat::from_euler(EulerRot::YXZ, cam.yaw, cam.pitch, 0.0);
    let mut dir = Vec3::ZERO;
    for (key, d) in [
        (KeyCode::KeyW, t.forward().as_vec3()),
        (KeyCode::KeyS, -t.forward().as_vec3()),
        (KeyCode::KeyA, -t.right().as_vec3()),
        (KeyCode::KeyD, t.right().as_vec3()),
        (KeyCode::KeyE, Vec3::Y),
        (KeyCode::KeyQ, -Vec3::Y),
    ] {
        if keys.pressed(key) {
            dir += d;
        }
    }
    let boost = if keys.pressed(KeyCode::ShiftLeft) {
        4.0
    } else {
        1.0
    };
    t.translation += dir.normalize_or_zero() * cam.speed * boost * time.delta_secs();
}

/// Frames the `--screenshot` waits for the texture loader to finish
/// before it takes the picture anyway (about 30 s at 60 fps).
const SCREENSHOT_TEXTURE_WAIT_FRAMES: u32 = 1800;

/// Saves the `--screenshot` after `--frames` frames of the scene (frames
/// behind the loading screen do not count, nor, with a scripted pause
/// armed, frames before the simulation pauses, nor, up to
/// [`SCREENSHOT_TEXTURE_WAIT_FRAMES`], frames while textures are still
/// streaming in, so the picture does not show placeholders), then exits.
/// With `--frames` and no screenshot the run ends after the same count.
#[allow(clippy::too_many_arguments)]
fn screenshot_after_frames(
    mut commands: Commands,
    options: Res<Options>,
    loading: Option<Res<exa_ui::LoadingStatus>>,
    textures: Option<Res<exa_assets::TextureLoader>>,
    mut texture_waits: Local<u32>,
    control: Res<exa_game::sim_control::SimControl>,
    time: Res<Time<Virtual>>,
    mut frames: Local<u32>,
    mut exit: MessageWriter<AppExit>,
    offscreen: Option<Res<exa_game::debug_shot::OffscreenImage>>,
) {
    if options.screenshot.is_none() && !options.frames_given {
        return;
    }
    if loading.is_some() || (control.waits_for_pause() && !time.is_paused()) {
        return;
    }
    if textures.is_some_and(|loader| !loader.is_idle())
        && *texture_waits < SCREENSHOT_TEXTURE_WAIT_FRAMES
    {
        *texture_waits += 1;
        return;
    }
    *frames += 1;
    if *frames == 1 {
        // The frames the count skipped for the texture loader: they run the
        // simulation, so a lockstep trace's length depends on them.
        info!(
            "--frames: counting from here, after {} frames waiting for textures",
            *texture_waits
        );
    }
    let Some(path) = &options.screenshot else {
        if *frames == options.frames {
            info!("--frames: {} frames played, exiting", options.frames);
            exa_physics::exit_trace::stage("--frames: the exit message written");
            exit.write(AppExit::Success);
        }
        return;
    };
    if *frames == options.frames {
        // Offscreen (a grid quadrant), the image the window's cameras
        // draw into. The run ends once the shot is saved: a fixed count of
        // frames after it was too short at a few hundred frames a second,
        // and the shot was lost ("sending on a closed channel").
        commands
            .spawn(exa_game::debug_shot::window_shot(offscreen.as_deref()))
            .observe(save_to_disk(path.clone()))
            .observe(
                |_: On<bevy::render::view::screenshot::ScreenshotCaptured>,
                 mut exit: MessageWriter<AppExit>| {
                    exit.write(AppExit::Success);
                },
            );
    }
    if *frames == options.frames + SCREENSHOT_EXIT_WAIT_FRAMES {
        warn!("--screenshot: no shot after {SCREENSHOT_EXIT_WAIT_FRAMES} frames; exiting");
        exit.write(AppExit::Success);
    }
}

/// Frames `--screenshot` waits for its shot to be saved before it exits
/// anyway.
const SCREENSHOT_EXIT_WAIT_FRAMES: u32 = 600;

/// A body blow, from the front, to every simulated character body at the
/// `--shove` frame, counted from the end of the loading screen.
#[allow(clippy::type_complexity)]
fn shove_at_frame(
    options: Res<Options>,
    loading: Option<Res<exa_ui::LoadingStatus>>,
    mut frames: Local<u32>,
    bodies: Query<
        (Entity, &GlobalTransform),
        (
            With<exa_physics::body::Ragdoll>,
            Without<exa_physics::prop::PropBody>,
        ),
    >,
    mut shoves: MessageWriter<exa_physics::body::Shove>,
) {
    let Some(at) = options.shove else { return };
    if loading.is_some() {
        return;
    }
    *frames += 1;
    if *frames == at {
        info!("shoving {} bodies", bodies.iter().count());
        for (body, gt) in &bodies {
            // A body blow from the front (the model faces +Z) to the lower
            // back, chest and head.
            for bone in [8, 9, 10] {
                shoves.write(exa_physics::body::Shove {
                    body,
                    bone,
                    velocity: gt.rotation() * Vec3::NEG_Z * 4.0,
                    daze: 0.5,
                    step: None,
                    sag: None,
                    light: false,
                });
            }
        }
    }
}

/// How far from the player `--kinesis-pick` looks for a prop (m).
const KINESIS_PICK_REACH: f32 = 5.0;
/// Frames past its frame `--kinesis-pick` waits for a kinesis to run.
const KINESIS_PICK_WAIT: u32 = 300;

/// The nearest of `bodies` (entity and centre, m) within
/// [`KINESIS_PICK_REACH`] of `player`, with its distance.
fn nearest_prop(
    player: Vec3,
    bodies: impl Iterator<Item = (Entity, Vec3)>,
) -> Option<(Entity, f32)> {
    bodies
        .map(|(e, c)| (e, (c - player).length()))
        .filter(|&(_, d)| d <= KINESIS_PICK_REACH)
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// `--kinesis-pick`: from that frame after loading, as soon as the player's
/// Kinesis runs (waiting up to [`KINESIS_PICK_WAIT`] frames), it takes the
/// nearest prop body within [`KINESIS_PICK_REACH`] (not a held item), as
/// the hand's pick hands it the prop it would lift. At the frame, a player
/// whose kinesis does not run has its powers and cast state logged.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn kinesis_pick_at_frame(
    options: Res<Options>,
    loading: Option<Res<exa_ui::LoadingStatus>>,
    mut frames: Local<u32>,
    mut done: Local<bool>,
    hook: Option<Res<exa_game::thaum::kinesis_live::KinesisPickHook>>,
    players: Query<&GlobalTransform, With<exa_game::player::Player>>,
    casters: Query<&exa_game::thaum::cast::PowerCaster, With<exa_game::player::PlayerBody>>,
    bodies: Query<
        (Entity, &exa_physics::body::Ragdoll),
        (
            With<exa_physics::prop::PropBody>,
            Without<exa_physics::grip::HeldGrip>,
        ),
    >,
    mut picks: MessageWriter<exa_game::thaum::kinesis_live::KinesisPicked>,
) {
    let Some(at) = options.kinesis_pick else {
        return;
    };
    if loading.is_some() || *done {
        return;
    }
    *frames += 1;
    if *frames < at {
        return;
    }
    let Some(caster) = hook.and_then(|h| h.0) else {
        if *frames == at {
            for c in &casters {
                let active: Vec<String> = c
                    .active
                    .iter()
                    .map(|e| format!("{:#x} state {}", e.id, e.state))
                    .collect();
                warn!(
                    "--kinesis-pick: the player runs no kinesis yet at frame {at} (active {active:?}, \
                     casting {:#x}, hook {:?}, focus {:.3}, last result {}); waiting",
                    c.body.casting, c.body.cast_hook, c.body.focus, c.last_result
                );
            }
        }
        if *frames > at + KINESIS_PICK_WAIT {
            warn!("--kinesis-pick: no kinesis ran within {KINESIS_PICK_WAIT} frames; giving up");
            *done = true;
        }
        return;
    };
    *done = true;
    let Some(player) = players.iter().next().map(GlobalTransform::translation) else {
        warn!("--kinesis-pick: no player");
        return;
    };
    let centres = bodies
        .iter()
        .filter_map(|(e, body)| Some((e, Vec3::from(body.parts.first()?.transform().translation))));
    match nearest_prop(player, centres) {
        Some((body, d)) => {
            info!(
                "--kinesis-pick: frame {}: the kinesis takes {body:?}, {d:.2} m from the player",
                *frames
            );
            picks.write(exa_game::thaum::kinesis_live::KinesisPicked {
                caster,
                body: Some(body),
            });
        }
        None => warn!("--kinesis-pick: no prop body within {KINESIS_PICK_REACH} m"),
    }
}

/// How far from the player `--shove-props` reaches (m), and the blow it
/// deals: 1.5 m/s away from the player and 1.5 m/s up.
/// `--mechanism-poke`: how long the door is pulled and the lever held
/// (frames), and how far ahead of the handle the pull's anchor sits (m).
const POKE_DOOR_FRAMES: u32 = 120;
const POKE_LEVER_FRAMES: u32 = 90;
const POKE_DOOR_LEAD: f32 = 0.5;

/// `--mechanism-poke`: at each of its frames after loading the hand takes the
/// nearest unlatched hinged door at its handle and pulls it open (its
/// anchor kept half a metre along the leaf's opening side, its local z) for
/// [`POKE_DOOR_FRAMES`], then lets go; the nearest lever is held at its
/// other detent for [`POKE_LEVER_FRAMES`], then let go. Everything after
/// is the live steps': the creaks, knocks and slams they sound and the
/// signals the lever sends. It runs after the hand's systems, which let go
/// of whatever the hand itself does not hold.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn poke_mechanisms_at_frame(
    options: Res<Options>,
    loading: Option<Res<exa_ui::LoadingStatus>>,
    mut frames: Local<u32>,
    mut fixed: ResMut<exa_physics::sim_app::FixedCommands>,
) {
    if options.mechanism_poke.is_empty() || loading.is_some() {
        return;
    }
    *frames += 1;
    // The latest poke due: each one turns the lever back to its other
    // detent (a second poke sends the opposite signal).
    let Some(at) = options
        .mechanism_poke
        .iter()
        .copied()
        .filter(|&f| f <= *frames)
        .max()
    else {
        return;
    };
    // The pokes write to the mechanisms' bodies: they land at the start of
    // the next fixed step, one per frame, in order.
    if *frames >= at {
        fixed.run(poke_mechanisms, (*frames, at));
    }
}

/// `--mechanism-poke`'s work for frame `frame` (run at the start of a fixed
/// step).
#[allow(clippy::type_complexity)]
fn poke_mechanisms(
    In((frame, at)): In<(u32, u32)>,
    clock: Res<exa_physics::body::BodyTicks>,
    mut poked: Local<(Option<Entity>, Option<Entity>)>,
    players: Query<&GlobalTransform, With<exa_game::player::Player>>,
    mut doors: Query<
        (
            Entity,
            &mut exa_physics::body::DoorBody,
            &mut exa_physics::body::Ragdoll,
        ),
        Without<exa_physics::body::LeverBody>,
    >,
    mut levers: Query<
        (
            Entity,
            &mut exa_physics::body::LeverBody,
            &mut exa_physics::body::Ragdoll,
        ),
        Without<exa_physics::body::DoorBody>,
    >,
) {
    // The way the leaf opens at its stop (its angle falls as it opens).
    let opening = |glue: &exa_physics::body::DoorBody, body: &exa_physics::body::Ragdoll| {
        let angle = glue.door.angle;
        (glue.stop_at(body, angle - 0.3) - glue.stop_at(body, angle)).normalize_or_zero()
    };
    if frame == at {
        let Some(player) = players.iter().next().map(GlobalTransform::translation) else {
            warn!("--mechanism-poke: no player");
            return;
        };
        let door = doors
            .iter()
            .filter(|(_, glue, _)| !glue.latched())
            .map(|(e, glue, _)| (e, glue.handle_point().distance(player)))
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((e, distance)) = door
            && let Ok((_, mut glue, mut body)) = doors.get_mut(e)
        {
            let handle = glue.handle_point();
            glue.take_hold(&mut body, handle);
            let anchor = handle + opening(&glue, &body) * POKE_DOOR_LEAD;
            glue.pull_to(&mut body, Some(anchor));
            info!(
                "--mechanism-poke: pulling door {e:?} {distance:.1} m away at ({:.2}, {:.2}, {:.2})",
                handle.x, handle.y, handle.z
            );
            poked.0 = Some(e);
        }
        let lever = levers
            .iter()
            .map(|(e, _, body)| {
                let c = Vec3::from(body.parts[0].transform().translation);
                (e, c.distance(player))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((e, distance)) = lever
            && let Ok((_, mut glue, mut body)) = levers.get_mut(e)
        {
            let l = &glue.lever;
            let second = l.detent0 + l.span;
            let target = if (l.last - l.detent0).abs() < (l.last - second).abs() {
                second
            } else {
                l.detent0
            };
            glue.lever.hand = target;
            glue.lever.held = true;
            body.wake_to(exa_physics::body::WAKE_COUNT);
            info!(
                "--mechanism-poke: turning lever {e:?} {distance:.1} m away from {:.3} to {target:.3} rad",
                glue.lever.last
            );
            poked.1 = Some(e);
        }
        return;
    }
    if frame < at {
        return;
    }
    let since = frame - at;
    if let Some(e) = poked.0
        && let Ok((_, mut glue, mut body)) = doors.get_mut(e)
    {
        if since < POKE_DOOR_FRAMES {
            // The hand's housekeeping lets go of a leaf it does not pull.
            if !glue.door.held {
                let handle = glue.handle_point();
                glue.take_hold(&mut body, handle);
            }
            let anchor = glue.handle_point() + opening(&glue, &body) * POKE_DOOR_LEAD;
            glue.pull_to(&mut body, Some(anchor));
            if since.is_multiple_of(20) {
                let d = &glue.door;
                info!(
                    "--mechanism-poke: tick {} door angle {:.3} (closed at {:.3}), shut {}, pull {}, latched {}, asleep {}",
                    clock.0,
                    d.angle,
                    d.shape.closed(),
                    d.closed,
                    d.pull,
                    d.latched,
                    body.asleep()
                );
            }
        } else {
            glue.let_go(&mut body);
            info!("--mechanism-poke: door {e:?} let go");
            poked.0 = None;
        }
    }
    if let Some(e) = poked.1
        && let Ok((_, mut glue, mut body)) = levers.get_mut(e)
    {
        if since < POKE_LEVER_FRAMES {
            glue.lever.held = true;
            body.wake_to(exa_physics::body::WAKE_COUNT);
            if since.is_multiple_of(20) {
                let l = &glue.lever;
                info!(
                    "--mechanism-poke: tick {} lever angle {:.3}, hand {:.3}, last {:.3}, countdown {}",
                    clock.0,
                    l.angle,
                    l.hand,
                    l.last,
                    body.countdown()
                );
            }
        } else {
            glue.let_go(&mut body);
            info!("--mechanism-poke: lever {e:?} let go");
            poked.1 = None;
        }
    }
}

const SHOVE_PROPS_REACH: f32 = 3.0;
const SHOVE_PROPS_SPEED: f32 = 1.5;
/// How often (ticks) `--shove-props` logs where the shoved bodies are.
const SHOVE_PROPS_EVERY: u64 = 50;

/// `--shove-props`: at that frame after loading, a blow to every prop body
/// within [`SHOVE_PROPS_REACH`] of the player, away from it and up; every
/// [`SHOVE_PROPS_EVERY`] ticks, where each one's first particle is; then,
/// once every one of them sleeps again, how far each moved and how long it
/// took.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn shove_props_at_frame(
    options: Res<Options>,
    loading: Option<Res<exa_ui::LoadingStatus>>,
    clock: Res<exa_physics::body::BodyTicks>,
    mut frames: Local<u32>,
    mut shoved: Local<Vec<(Entity, Vec3)>>,
    mut since: Local<u64>,
    mut reported: Local<u64>,
    players: Query<&GlobalTransform, With<exa_game::player::Player>>,
    bodies: Query<(Entity, &exa_physics::body::Ragdoll), With<exa_physics::prop::PropBody>>,
    mut shoves: MessageWriter<exa_physics::body::Shove>,
) {
    let Some(at) = options.shove_props else {
        return;
    };
    if loading.is_some() {
        return;
    }
    *frames += 1;
    let centre =
        |body: &exa_physics::body::Ragdoll| Vec3::from(body.parts[0].transform().translation);
    if *frames == at {
        let Some(player) = players.iter().next().map(GlobalTransform::translation) else {
            warn!("--shove-props: no player");
            return;
        };
        for (e, body) in &bodies {
            let c = centre(body);
            let away = (c - player).with_y(0.0);
            if away.length() > SHOVE_PROPS_REACH {
                continue;
            }
            let velocity = (away.normalize_or(Vec3::X) + Vec3::Y) * SHOVE_PROPS_SPEED;
            for bone in 0..body.parts.len() {
                shoves.write(exa_physics::body::Shove {
                    body: e,
                    bone,
                    velocity,
                    daze: 0.0,
                    step: None,
                    sag: None,
                    light: false,
                });
            }
            shoved.push((e, c));
        }
        *since = clock.0;
        info!(
            "--shove-props: shoved {} prop bodies near {player}",
            shoved.len()
        );
        return;
    }
    if *frames <= at + 1 || shoved.is_empty() {
        return;
    }
    // Every 50 ticks until they settle, where each shoved body is, in
    // full: runs (lockstep) compare prop by prop.
    let after = clock.0 - *since;
    if after / SHOVE_PROPS_EVERY > *reported {
        *reported = after / SHOVE_PROPS_EVERY;
        let at: Vec<String> = shoved
            .iter()
            .map(|(e, _)| match bodies.get(*e) {
                Ok((_, b)) => format!("{:?}", b.parts[0].positions[0].to_array()),
                Err(_) => "removed".into(),
            })
            .collect();
        info!("--shove-props: {after} ticks after: {}", at.join(" "));
    }
    // A body removed below the world counts as settled.
    let all_asleep = shoved
        .iter()
        .all(|(e, _)| bodies.get(*e).map_or(true, |(_, b)| b.asleep()));
    if !all_asleep {
        return;
    }
    let moved: Vec<String> = shoved
        .iter()
        .map(|(e, from)| match bodies.get(*e) {
            Ok((_, b)) => {
                let d = centre(b) - *from;
                format!("{:.0} cm ({:+.0} up)", d.length() * 100.0, d.y * 100.0)
            }
            Err(_) => "removed".into(),
        })
        .collect();
    info!(
        "--shove-props: all {} asleep again after {} ticks; moved {}",
        shoved.len(),
        clock.0 - *since,
        moved.join(", ")
    );
    shoved.clear();
}

/// The fight starts when the level shows: every duellist (not a level
/// character, whose rating of the player engages it) enters combat,
/// and in a practice or arena fight (not the arena hub) the player's
/// combat mode turns on, as the original turns it on at every fight start.
fn start_fight(
    view: Res<View>,
    loading: Option<Res<exa_ui::LoadingStatus>>,
    ticks: Option<Res<exa_physics::body::BodyTicks>>,
    mut started: Local<bool>,
    mut duellists: Query<(Entity, &mut exa_ai::Duellist), Without<exa_ai::brain::Npc>>,
    mut players: Query<(Entity, &mut exa_game::player::PlayerBody)>,
    mut fixed: Option<ResMut<exa_physics::sim_app::FixedCommands>>,
) {
    let View::Play(level) = &*view else { return };
    if *started || loading.is_some() || duellists.is_empty() {
        return;
    }
    *started = true;
    let now = ticks.as_ref().map_or(0, |ticks| ticks.millis());
    // Both writes land on the simulation's copies at its next step, not as
    // the frame's whole copies, which a free-running simulation's newer
    // steps (the duellist's roll, the player's aim) would lose.
    for (entity, mut duellist) in &mut duellists {
        let engage = move |duellist: &mut exa_ai::Duellist| {
            if duellist.reaction_ms == 0 {
                duellist.engaged = true;
            } else {
                // The original's practice opponent waits its reaction delay
                // in the AI's two millisecond timers.
                duellist.engage_at_ms = Some(now.saturating_add(u64::from(duellist.reaction_ms)));
            }
        };
        match fixed.as_deref_mut() {
            Some(fixed) => fixed.write(entity, &mut duellist, engage),
            None => engage(&mut duellist),
        }
    }
    if fight_level(level) {
        for (entity, mut player) in &mut players {
            let combat = |player: &mut exa_game::player::PlayerBody| {
                player.set_combat(true);
            };
            match fixed.as_deref_mut() {
                Some(fixed) => fixed.write(entity, &mut player, combat),
                None => combat(&mut player),
            }
        }
        info!("the fight starts: combat mode on");
    } else {
        info!("the fight starts");
    }
}

/// A board pick in the hub asks for a career match: the career stays in the
/// running `ArenaCareer`, the launch is kept in [`PendingArenaLaunch`], and
/// the level changes to the drawn arena in process (the original's own
/// launch, no restarted process and no hand-off file). The launch arrives
/// as the match start, once the transition screen the Begin or the rematch
/// opened is black (`exa_game::arena_fade`).
fn launch_arena_match(
    mut commands: Commands,
    mut launches: MessageReader<exa_game::arena_fade::ArenaMatchStart>,
    loading: Option<Res<exa_ui::LoadingStatus>>,
    mut changes: MessageWriter<exa_world::level_lifecycle::LevelChangeRequest>,
) {
    if loading.is_some() {
        return;
    }
    for exa_game::arena_fade::ArenaMatchStart(launch) in launches.read() {
        let Some(map) = exa_game::arena_match::ARENA_MAPS.get(launch.arena) else {
            warn!("arena match launch: no arena {}", launch.arena);
            continue;
        };
        info!(
            "arena match launch: {} (template {}) at {}",
            map.name, launch.template, launch.track.name
        );
        commands.insert_resource(PendingArenaLaunch(launch.clone()));
        // The launch is an in-process level change: the new level's
        // collision is built while the loading screen shows.
        changes.write(exa_world::level_lifecycle::LevelChangeRequest::change(
            map.name, 0,
        ));
        return;
    }
}

/// The live match's exit: the settled match returns to the hub's level in
/// process, with the career resource and the return placement the settle
/// wrote. A dead manager's leave to the title runs behind the flow's
/// transition screen; without the flow the match only logs it.
fn arena_exit(
    mut commands: Commands,
    mut exits: MessageReader<exa_game::arena_live::ArenaExit>,
    loading: Option<Res<exa_ui::LoadingStatus>>,
    mut hub: Option<ResMut<exa_game::arena_hub_live::ArenaHub>>,
    mut changes: MessageWriter<exa_world::level_lifecycle::LevelChangeRequest>,
) {
    if loading.is_some() {
        exits.clear();
        return;
    }
    let Some(arena_exit) = exits.read().next().cloned() else {
        return;
    };
    match arena_exit {
        exa_game::arena_live::ArenaExit::Hub => {
            info!("arena return: level change to the hub");
            if let Some(hub) = hub.as_mut() {
                hub.returned = Some(exa_game::arena_session::RETURN_PLACEMENT);
            }
            commands.remove_resource::<exa_game::arena_match::ArenaMatch>();
            commands.remove_resource::<exa_game::arena_live::ArenaScene>();
            changes.write(exa_world::level_lifecycle::LevelChangeRequest::change(
                "arenahub", 0,
            ));
        }
        exa_game::arena_live::ArenaExit::MainMenu => {
            info!("arena match: the manager is dead (no flow: the title is not shown)");
        }
    }
}

/// Whether the original fights in `level` with combat mode on from the
/// start: practice and arena fights, not the arena hub.
fn fight_level(level: &str) -> bool {
    use exa_world::start::{Mode, mode};
    let hub = level
        .strip_suffix(".rfc")
        .unwrap_or(level)
        .eq_ignore_ascii_case("arenahub");
    matches!(mode(level), Some(Mode::Practice | Mode::Arena)) && !hub
}

fn autowalk(
    options: Res<Options>,
    loading: Option<Res<exa_ui::LoadingStatus>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
) {
    if options.autowalk {
        // Unattended: only the scripted key, whatever reaches the window,
        // and only once the level shows (the walk starts where the level's
        // view does, however long the load took).
        keys.reset_all();
        if loading.is_none() {
            keys.press(KeyCode::KeyW);
        }
    }
}

/// `--arena-fell <frame>`: at that frame after the load every arena
/// opponent (a scene body off the company's side) drops dead, so the match
/// tick ends the round and the end screen opens. A debug tool: the bodies
/// do not collapse, only their condition and health change. The change is
/// a write to simulation data: it is posted to the start of the next fixed
/// step ([`drop_dead`]), wherever the step runs.
#[allow(clippy::type_complexity)]
fn fell_arena_opponents(
    options: Res<Options>,
    loading: Option<Res<exa_ui::LoadingStatus>>,
    mut frames: Local<u32>,
    bodies: Query<
        (Entity, &exa_game::scene_bodies::SceneFighter),
        (With<exa_combat::Condition>, With<exa_combat::Fighter>),
    >,
    mut fixed: ResMut<exa_physics::sim_app::FixedCommands>,
) {
    let Some(at) = options.arena_fell else {
        return;
    };
    if loading.is_some() || *frames > at {
        return;
    }
    *frames += 1;
    if *frames != at {
        return;
    }
    let felled: Vec<Entity> = bodies
        .iter()
        .filter(|(_, body)| !body.company)
        .map(|(e, _)| e)
        .collect();
    info!("arena fell: {} opponents drop dead", felled.len());
    fixed.run(drop_dead, felled);
}

/// `--arena-fell`'s drop of `bodies` (run at the start of a fixed step):
/// dead, with no health left.
fn drop_dead(
    In(bodies): In<Vec<Entity>>,
    mut fighters: Query<(&mut exa_combat::Condition, &mut exa_combat::Fighter)>,
) {
    for entity in bodies {
        if let Ok((mut condition, mut fighter)) = fighters.get_mut(entity) {
            *condition = exa_combat::Condition::DEAD;
            fighter.health.red = 0.0;
            fighter.health.yellow = 0.0;
        }
    }
}

/// `--give`: the player starts with the listed items in its pack, given as
/// an item is given to a character whose pack is not open
/// ([`exa_items::possession::Possessions::give`]). A debug tool.
fn give_items(
    options: Res<Options>,
    mut players: Query<
        (Entity, &mut exa_items::possession::Possessions),
        Added<exa_game::player::PlayerBody>,
    >,
) {
    if options.give.is_empty() {
        return;
    }
    for (player, mut possessions) in &mut players {
        for &id in &options.give {
            possessions.give(id, 0);
        }
        info!("give: the player {player:?} carries {:?}", options.give);
    }
}

/// The debug duellist `--opponent` spawns (not a level's characters, which
/// carry a duellist too).
#[derive(Component, Debug, Clone, Copy)]
struct DebugDuellist;

/// `--undead-opponent <frame>`: at that frame after the load the living
/// debug duellist ([`DebugDuellist`]) collapses (as a killing blow starts it: the collapse clip, its
/// dying tick, then death writing the rise clock), so the AI manager's rise
/// rule can raise it 10 s after it dies. A debug tool.
#[allow(clippy::type_complexity)]
fn fell_undead_opponent(
    options: Res<Options>,
    loading: Option<Res<exa_ui::LoadingStatus>>,
    mut frames: Local<u32>,
    duellists: Query<Entity, (With<DebugDuellist>, Without<exa_game::player::PlayerBody>)>,
    mut fixed: ResMut<exa_physics::sim_app::FixedCommands>,
) {
    let Some(at) = options.undead_opponent else {
        return;
    };
    if loading.is_some() || *frames > at {
        return;
    }
    *frames += 1;
    if *frames != at {
        return;
    }
    for entity in &duellists {
        fixed.run(collapse_undead, entity);
    }
}

/// `--undead-opponent`'s collapse of `entity` (run at the start of a fixed
/// step).
fn collapse_undead(
    In(entity): In<Entity>,
    mut commands: Commands,
    mut duellists: Query<(
        &mut exa_combat::Condition,
        Option<&mut exa_combat::StateFlags>,
        &mut exa_anim::Animator,
        &mut exa_physics::body::Ragdoll,
        &exa_combat::Fighter,
    )>,
) {
    let Ok((mut condition, flags, mut anim, mut body, fighter)) = duellists.get_mut(entity) else {
        return;
    };
    let Some(energy) = body.drive.as_ref().map(|d| d.energy) else {
        return;
    };
    let mut word = flags.as_deref().copied().unwrap_or_default();
    if !exa_combat::collapse::start_collapse(
        &mut condition,
        &mut word,
        &mut anim,
        Some(&mut body),
        energy,
        None,
    ) {
        return;
    }
    match flags {
        Some(mut f) => *f = word,
        None => {
            commands.entity(entity).insert(word);
        }
    }
    commands
        .entity(entity)
        .insert(exa_combat::collapse::Collapse::default());
    info!(
        "undead opponent {entity:?} collapses: rules {:#x} (may rise {}), red {:.3}",
        fighter.stats.rules.0,
        fighter.stats.rules.0 & exa_formats::character_stats::BodyRules::MAY_RISE != 0,
        fighter.health.red
    );
}

/// `--fell-player <frame>`: at that frame after the load the player
/// collapses as a blow that empties its yellow health starts it (the
/// collapse clip, its dying tick, then death); its red health is kept, so
/// the story hook knocks it out rather than ending the session. A debug
/// tool.
#[allow(clippy::type_complexity)]
fn fell_player(
    options: Res<Options>,
    loading: Option<Res<exa_ui::LoadingStatus>>,
    mut frames: Local<u32>,
    players: Query<Entity, With<exa_game::player::PlayerBody>>,
    mut fixed: ResMut<exa_physics::sim_app::FixedCommands>,
) {
    let Some(at) = options.fell_player else {
        return;
    };
    if loading.is_some() || *frames > at {
        return;
    }
    *frames += 1;
    if *frames != at {
        return;
    }
    // The collapse is a write to simulation data: it lands at the start of
    // the next fixed step, wherever the step runs.
    for entity in &players {
        fixed.run(collapse_player, (entity, at, "fell player"));
    }
}

/// `--hurt-casters <r>`: as it appears, every character other than the
/// player that knows a power (a duellist given `--opponent-powers`, a
/// level's caster such as exanima67's GdnShaperD) has its yellow and red
/// health set to `r` of its most, once per body. A debug tool: the AI's
/// summoning is only ready at three quarters or less.
#[allow(clippy::type_complexity)]
fn hurt_casters(
    options: Res<Options>,
    casters: Query<
        Entity,
        (
            With<exa_game::thaum::cast::PowerCaster>,
            With<exa_combat::Fighter>,
            Without<exa_game::player::PlayerBody>,
        ),
    >,
    mut seen: Local<std::collections::HashSet<Entity>>,
    mut fixed: ResMut<exa_physics::sim_app::FixedCommands>,
) {
    let Some(share) = options.hurt_casters else {
        return;
    };
    for entity in &casters {
        if !seen.insert(entity) {
            continue;
        }
        // A write to simulation data: it lands at the start of the next
        // fixed step.
        fixed.post(move |world: &mut World| {
            if let Some(mut fighter) = world.get_mut::<exa_combat::Fighter>(entity) {
                let health = share * fighter.health.max;
                fighter.health.yellow = health;
                fighter.health.red = health;
                info!("hurt casters: {entity:?} at {share} of its health ({health:.5})");
            }
        });
    }
}

/// `--fell-nearest <frame>`: at that frame after the load the living
/// character body nearest the player collapses as `--fell-player`'s does
/// (its yellow health emptied, the collapse clip, its dying tick, then
/// death), whatever its race. A debug tool for the bodies' collapse and
/// death.
#[allow(clippy::type_complexity)]
fn fell_nearest(
    options: Res<Options>,
    loading: Option<Res<exa_ui::LoadingStatus>>,
    mut frames: Local<u32>,
    players: Query<&GlobalTransform, With<exa_game::player::PlayerBody>>,
    bodies: Query<
        (Entity, &GlobalTransform, &exa_combat::Condition),
        (
            With<exa_physics::body::Ragdoll>,
            With<exa_combat::Fighter>,
            Without<exa_game::player::PlayerBody>,
        ),
    >,
    mut fixed: ResMut<exa_physics::sim_app::FixedCommands>,
) {
    let Some(at) = options.fell_nearest else {
        return;
    };
    if loading.is_some() || *frames > at {
        return;
    }
    *frames += 1;
    if *frames != at {
        return;
    }
    let Some(player) = players.iter().next().map(|g| g.translation()) else {
        return;
    };
    let nearest = bodies
        .iter()
        .filter(|(_, _, condition)| **condition != exa_combat::Condition::DEAD)
        .map(|(entity, g, _)| (entity, g.translation().distance(player)))
        .min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((entity, distance)) = nearest {
        info!("fell nearest: {entity:?}, {distance:.2} m from the player");
        fixed.run(collapse_player, (entity, at, "fell nearest"));
    }
}

/// `--fell-player`'s (and `--fell-nearest`'s, named by `who`) collapse of
/// `entity` (run at the start of a fixed step).
fn collapse_player(
    In((entity, at, who)): In<(Entity, u32, &'static str)>,
    mut commands: Commands,
    mut players: Query<(
        &mut exa_combat::Condition,
        Option<&mut exa_combat::StateFlags>,
        &mut exa_anim::Animator,
        &mut exa_physics::body::Ragdoll,
        &mut exa_combat::Fighter,
    )>,
) {
    let Ok((mut condition, flags, mut anim, mut body, mut fighter)) = players.get_mut(entity)
    else {
        return;
    };
    let Some(energy) = body.drive.as_ref().map(|d| d.energy) else {
        return;
    };
    let mut word = flags.as_deref().copied().unwrap_or_default();
    if !exa_combat::collapse::start_collapse(
        &mut condition,
        &mut word,
        &mut anim,
        Some(&mut body),
        energy,
        None,
    ) {
        return;
    }
    fighter.health.yellow = 0.0;
    match flags {
        Some(mut f) => *f = word,
        None => {
            commands.entity(entity).insert(word);
        }
    }
    commands
        .entity(entity)
        .insert(exa_combat::collapse::Collapse::default());
    info!(
        "{who}: {entity:?} collapses at frame {at}, red {:.3}",
        fighter.health.red
    );
}

/// The text a scripted press of `key` types: the lower-case letter or the
/// digit, as an unshifted key types it.
fn typed_text(key: KeyCode) -> Option<&'static str> {
    const LETTERS: [(KeyCode, &str); 26] = [
        (KeyCode::KeyA, "a"),
        (KeyCode::KeyB, "b"),
        (KeyCode::KeyC, "c"),
        (KeyCode::KeyD, "d"),
        (KeyCode::KeyE, "e"),
        (KeyCode::KeyF, "f"),
        (KeyCode::KeyG, "g"),
        (KeyCode::KeyH, "h"),
        (KeyCode::KeyI, "i"),
        (KeyCode::KeyJ, "j"),
        (KeyCode::KeyK, "k"),
        (KeyCode::KeyL, "l"),
        (KeyCode::KeyM, "m"),
        (KeyCode::KeyN, "n"),
        (KeyCode::KeyO, "o"),
        (KeyCode::KeyP, "p"),
        (KeyCode::KeyQ, "q"),
        (KeyCode::KeyR, "r"),
        (KeyCode::KeyS, "s"),
        (KeyCode::KeyT, "t"),
        (KeyCode::KeyU, "u"),
        (KeyCode::KeyV, "v"),
        (KeyCode::KeyW, "w"),
        (KeyCode::KeyX, "x"),
        (KeyCode::KeyY, "y"),
        (KeyCode::KeyZ, "z"),
    ];
    const DIGITS: [(KeyCode, &str); 10] = [
        (KeyCode::Digit0, "0"),
        (KeyCode::Digit1, "1"),
        (KeyCode::Digit2, "2"),
        (KeyCode::Digit3, "3"),
        (KeyCode::Digit4, "4"),
        (KeyCode::Digit5, "5"),
        (KeyCode::Digit6, "6"),
        (KeyCode::Digit7, "7"),
        (KeyCode::Digit8, "8"),
        (KeyCode::Digit9, "9"),
    ];
    LETTERS
        .iter()
        .chain(DIGITS.iter())
        .find(|(code, _)| *code == key)
        .map(|(_, text)| *text)
}

/// `--press` and `--click`: presses each scripted key or mouse button (and
/// clicks the left mouse button) at its frame, counted from the end of the
/// load, holds it over its frames, and lets it go at the range's end (the
/// frame after, for a tap or a click).
#[allow(clippy::too_many_arguments)]
pub(crate) fn press_keys(
    options: Res<Options>,
    loading: Option<Res<exa_ui::LoadingStatus>>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut buttons: ResMut<ButtonInput<MouseButton>>,
    mut pointer: Option<ResMut<exa_ui::ScriptedPointer>>,
    mut wheel: MessageWriter<bevy::input::mouse::MouseWheel>,
    mut typed: MessageWriter<bevy::input::keyboard::KeyboardInput>,
    window: Query<Entity, With<bevy::window::PrimaryWindow>>,
    mut frames: Local<u32>,
) {
    if (options.press.is_empty()
        && options.clicks.is_empty()
        && options.clicks_at.is_empty()
        && options.drags_at.is_empty()
        && options.wheels.is_empty())
        || loading.is_some()
    {
        return;
    }
    *frames += 1;
    let frame = *frames;
    // `--wheel`: the turn in lines (a notch is 120 of the original's units).
    for &(delta, at) in &options.wheels {
        if at == frame
            && let Ok(window) = window.single()
        {
            info!("turning the wheel by {delta}");
            wheel.write(bevy::input::mouse::MouseWheel {
                unit: bevy::input::mouse::MouseScrollUnit::Line,
                x: 0.0,
                y: delta as f32 / 120.0,
                window,
                phase: bevy::input::touch::TouchPhase::Moved,
            });
        }
    }
    for (press, over) in &options.press {
        if frame == over.start {
            info!("pressing {press:?}");
            // A letter or digit is also typed (the creator's name field
            // reads the typed text, not the held keys).
            if let crate::Press::Key(key) = *press
                && let Some(text) = typed_text(key)
                && let Ok(window) = window.single()
            {
                typed.write(bevy::input::keyboard::KeyboardInput {
                    key_code: key,
                    logical_key: bevy::input::keyboard::Key::Character(text.into()),
                    state: bevy::input::ButtonState::Pressed,
                    text: Some(text.into()),
                    repeat: false,
                    window,
                });
            }
        }
        let held = over.contains(&frame);
        let let_go = frame == over.end;
        match *press {
            crate::Press::Key(key) if held => keys.press(key),
            crate::Press::Key(key) if let_go => keys.release(key),
            crate::Press::Button(button) if held => buttons.press(button),
            crate::Press::Button(button) if let_go => buttons.release(button),
            _ => {}
        }
    }
    for &at in &options.clicks {
        if at == frame {
            info!("clicking the left mouse button");
            buttons.press(MouseButton::Left);
        } else if at + 1 == frame {
            buttons.release(MouseButton::Left);
        }
    }
    // `--click-at`: the pointer moves on the press's frame and stays for
    // the release on the next.
    // `--drag-at`: pressed at the first point, the pointer moves to the
    // second by the end frame and the button lets go on the frame after.
    for &(from, to, at, end) in &options.drags_at {
        if at == frame {
            info!("dragging from {from:?} to {to:?}");
            if let Some(pointer) = pointer.as_deref_mut() {
                pointer.0 = Some(Vec2::from(from));
            }
            buttons.press(MouseButton::Left);
        } else if frame > at && frame <= end {
            if let Some(pointer) = pointer.as_deref_mut() {
                let t = (frame - at) as f32 / (end - at) as f32;
                pointer.0 = Some(Vec2::from(from).lerp(Vec2::from(to), t));
            }
        } else if frame == end + 1 {
            buttons.release(MouseButton::Left);
        }
    }
    for &(point, at) in &options.clicks_at {
        if at == frame {
            info!("clicking the left mouse button at {point:?}");
            if let Some(pointer) = pointer.as_deref_mut() {
                pointer.0 = Some(Vec2::from(point));
            }
            buttons.press(MouseButton::Left);
        } else if at + 1 == frame {
            buttons.release(MouseButton::Left);
        }
    }
}

/// What placing a level's characters reads: the races, the role
/// database, the player they rate and whether the level is a story level.
struct Placing<'a> {
    races: &'a [exa_formats::races::Race],
    book: &'a exa_formats::roles::RoleDb,
    player: Entity,
    story: bool,
}

/// A body model's scene tree, as the saved-pose placement reads it: each
/// node's bone number, parent and built local frame.
fn pose_nodes(model: &exa_assets::model::Model) -> Vec<exa_character::pose::PoseNode> {
    model
        .nodes
        .iter()
        .map(|n| exa_character::pose::PoseNode {
            bone: exa_formats::rsq::bone_index(&n.name).filter(|&b| b >= 1),
            parent: n.parent,
            local: exa_character::pose::rows_of(&n.transform),
        })
        .collect()
}

/// Spawns a level's placed characters in their race's bodies, standing where
/// the level puts them — or, for the dead, lying on the pose the level saved
/// — those of human frame dressed in their own items, each with the stats its
/// record and race give it. The living carry a brain: their record's roles,
/// their relations and their traits; those with a physical body also rate
/// the player and duel it once their rating turns hostile. Every race is
/// physical ([`physical_frame`]). Logs the bodies built per race. Returns how many
/// were spawned and how many had no body.
fn spawn_placed_characters(
    commands: &mut Commands,
    loader: &mut ModelLoader,
    placing: &Placing<'_>,
    placed: &[exa_world::PlacedCharacter],
    mut built: Option<&mut Vec<Entity>>,
) -> (usize, usize) {
    let (races, story) = (placing.races, placing.story);
    let (mut spawned, mut missing) = (0, 0);
    // The brains' jitter draws (the engine's shared generator is not kept).
    let mut roll = 0u32;
    let started = std::time::Instant::now();
    // Per race byte: bodies built, and how many of them physical.
    let mut by_race: std::collections::BTreeMap<u8, (usize, usize)> = Default::default();
    for c in placed {
        let race = exa_formats::races::of_character(races, c.race);
        let model_name = race.map_or_else(|| model::BODY_MODEL.to_string(), |r| r.model());
        let moveset = race.map_or("Default", |r| r.moveset()).to_string();
        // The body takes the record's physique, as the original's builder
        // morphs it (races without a morph body keep the model's).
        let morph = exa_assets::BodyMorph::of_model(
            &model_name,
            exa_formats::morph::Physique::of_record(&c.record),
        );
        let Some(body) = loader.morphed_model(PackKind::Resource, &model_name, Some(&morph)) else {
            missing += 1;
            continue;
        };
        let (skin_look, skin_composite) = character_skin_at(
            loader.cache.textures.settings().texture_detail,
            loader.game,
            &model_name,
            &c.record,
            race.map_or(0, |r| r.look),
            &morph.physique,
            c.record.id ^ 0x51ED_270B,
        );
        // Every race is built physical; only a race whose look word dresses
        // it wears its record's items (`Race::wears_apparel`).
        let physical = physical_frame(c.race);
        let dressed = race.is_some_and(exa_formats::races::Race::wears_apparel);
        // The init, then the armour pass's encumbrance.
        let stats = CharacterStats::derive(
            &c.record,
            race,
            Spawn {
                story,
                dead: c.dead,
            },
        )
        .with_encumbrance(c.encumbrance)
        .with_weightless(c.specials.weightless);
        // A body without a physical frame has no links to lie down with.
        if c.dead && !physical {
            missing += 1;
            continue;
        }
        // A level's dead are placed where the level saved them; only the
        // command line's synthetic corpse is built standing and falls.
        let placed_pose =
            (c.dead && !c.fall).then(|| exa_character::pose::place(&pose_nodes(&body), &c.pose));
        let root_at = placed_pose
            .as_ref()
            .map_or(c.position + Vec3::Y * 0.05, |p| Vec3::from_array(p.frame));
        if let Some(placed) = &placed_pose {
            let records = match &c.pose {
                exa_formats::characters::SavedPose::Tree(t) => t.len(),
                exa_formats::characters::SavedPose::Flat(f) => f.len(),
                exa_formats::characters::SavedPose::None => 0,
            };
            info!(
                "{} lies dead on its saved pose ({records} records), its frame at {:?} (placed at {:?})",
                c.name, placed.frame, c.position
            );
        }
        let mut root = commands.spawn((
            Transform::from_translation(root_at),
            Visibility::default(),
            Name::new(c.name.clone()),
            exa_world::room_view::RoomTracked,
            exa_world::level_lifecycle::LevelEntity,
        ));
        if !c.dead {
            root.insert(exa_physics::CharacterBody::default());
        }
        let root = root.id();
        let (model, entities) = exa_world::spawn_model_nodes(commands, &body, None);
        // A numbered node with its own body chunk (the demon's tail and
        // wings) keeps it for the body builder.
        if physical {
            let divisor = exa_formats::races::body_of_character(races, c.race).mass_divisor;
            for (i, &entity) in entities.iter().enumerate() {
                if let Some(rigid) = &body.nodes[i].rigid
                    && exa_formats::rsq::bone_index(&body.nodes[i].name).is_some_and(|b| b >= 1)
                {
                    commands
                        .entity(entity)
                        .insert(exa_game::limp::own_part_body(rigid, divisor));
                }
            }
        }
        if let Some(placed) = &placed_pose {
            // Every body part sits on its saved world frame; the character
            // frame carries the restored root's translation, and the model
            // keeps its built orientation. The body parts are attached
            // here, as the pose pass writes them, with the built frames as
            // their rest (skinning keeps that bind pose).
            for (i, &entity) in entities.iter().enumerate() {
                commands
                    .entity(entity)
                    .insert(exa_character::pose::transform(&placed.locals[i]));
                if let Some(bone) =
                    exa_formats::rsq::bone_index(&body.nodes[i].name).filter(|&b| b >= 1)
                {
                    commands.entity(entity).insert(exa_anim::BodyPart {
                        bone,
                        rest: body.nodes[i].transform,
                    });
                }
            }
            // Dead (0xA00), muscles off and registered at rest: the body
            // runs one tick and sleeps. Its Defence stance (motion 3,
            // `spawn::CORPSE_MOTION`) is never sampled, so no animator is
            // attached.
            commands.entity(model).insert((
                Transform::IDENTITY,
                exa_anim::SkinnedRoot,
                exa_physics::body::PlacedCorpse::default(),
                exa_combat::Condition::DEAD,
            ));
        } else if c.dead {
            // The command line's corpse: no saved pose, so it keeps the
            // built pose and collapses limp, as Exarust always did.
            for (i, &entity) in entities.iter().enumerate() {
                if let Some(bone) =
                    exa_formats::rsq::bone_index(&body.nodes[i].name).filter(|&b| b >= 1)
                {
                    commands.entity(entity).insert(exa_anim::BodyPart {
                        bone,
                        rest: body.nodes[i].transform,
                    });
                }
            }
            commands.entity(model).insert((
                Transform::from_rotation(Quat::from_rotation_y(c.yaw)),
                exa_anim::SkinnedRoot,
                exa_physics::body::GoLimp::default(),
                exa_combat::Condition::DEAD,
            ));
        } else if physical {
            let body = exa_formats::races::body_of_character(races, c.race);
            // The character init's presets over the race record (the golems'
            // arm relaxation and link smoothing).
            commands.entity(model).insert(exa_physics::body::Physical {
                race: exa_physics::body::RaceMuscles {
                    hovers: race.is_some_and(|r| r.flags & exa_formats::races::HOVERS != 0),
                    ..character_muscles(&body, &stats)
                },
                stats: body_stats(&stats),
                ..default()
            });
        }
        // What the record holds picks its moveset, and the attach pass
        // hangs the off hand's shield or second weapon beside the main
        // hand's weapon (`Wielded` below), each on its own flipped side
        // when its hand asks; the last weapon's flag sets the half-sword
        // hold.
        let plan = exa_character::spawn::equip_hands(&c.record, |hand, _| {
            let item = c.hands.get(hand)?.as_ref()?;
            Some(exa_character::spawn::HandEntry {
                model: item.model.clone(),
                weapon: item.weapon,
                shield: item.shield,
                shield_record: item.shield_record,
                torch: item.torch,
            })
        });
        // The dead keep their hands' moveset but hang no off-hand item: the
        // corpse spawn equips without the attach pass.
        let hands = if c.dead {
            exa_character::offhand::hands_of(&plan)
        } else {
            exa_character::offhand::insert_equipped(&mut commands.entity(model), &plan)
        };
        commands.entity(model).insert((
            hands,
            exa_character::record::CharacterData::of_record(c.record.clone()),
            exa_character::Outfit(
                c.worn
                    .iter()
                    .filter(|_| dressed)
                    .map(|w| exa_character::Garment {
                        model: w.model.clone(),
                        appearance: w.appearance,
                        hides: Some(w.hides),
                        armour: w.armour,
                    })
                    .collect(),
            ),
            {
                let mut fighter =
                    exa_combat::Fighter::of_stats(race, stats).with_perks(c.record.perks());
                // A worn item of special kind 2 grants the second wind.
                fighter.second_wind.granted = c.specials.second_wind;
                // The import spawn builder's last write: the record's red
                // and yellow shares (a saved level's wounds come back).
                exa_game::save_live::restore_placed_pools(&c.record, &mut fighter);
                fighter
            },
            // What it holds, wears and carries, as its record keeps it.
            exa_items::possession::Possessions::of_record(&c.record),
            race.map_or_else(
                exa_character::RaceWeaponry::default,
                exa_character::RaceWeaponry::of_race,
            ),
            morph,
            skin_look,
            exa_assets::BodyModel(model_name.clone()),
            exa_character::hair::Hair {
                // Only a race whose look word has hair grows it.
                style: if race.is_some_and(|r| r.look & exa_formats::races::LOOK_HAIR != 0) {
                    c.record.hair_style
                } else {
                    0
                },
                colour: [
                    c.record.hair_colour[0],
                    c.record.hair_colour[1],
                    c.record.hair_colour[2],
                ],
                feral: exa_character::look::build_feral(&c.record),
                light_variant: c.record.profession_rest & 0x1_0000 != 0,
                head_word: c.worn.iter().fold(0, |w, g| w | g.head_word),
            },
            ChildOf(root),
        ));
        if let Some(job) = skin_composite {
            commands.entity(model).insert(job);
        }
        if !c.dead {
            commands.entity(model).insert((
                Transform::from_rotation(Quat::from_rotation_y(c.yaw)),
                // Without a saved motion a character starts in Idle, or in
                // Stand 2 when its race word carries the AI bit (the golems).
                exa_anim::Animator::new(
                    &moveset,
                    exa_ai::golem::start_action(c.record.profession()),
                ),
            ));
        }
        if !c.dead && !c.powers.is_empty() {
            // A save's running powers, rebuilt once the body has its mind.
            commands
                .entity(model)
                .insert(exa_game::power_save::SavedPowers(c.powers.clone()));
        }
        if !c.dead && (c.motion.is_some() || c.ai_home.is_some()) {
            // A save's motion state and AI home, put back once the body is
            // in.
            commands
                .entity(model)
                .insert(exa_game::level_save::SavedCharacterState {
                    motion: c.motion,
                    ai_home: c.ai_home,
                });
        }
        if let Some((model_name, weapon)) = &c.held {
            commands.entity(model).insert(exa_character::Wielded {
                model: model_name.clone(),
                weapon: *weapon,
            });
        }
        if !c.dead {
            // The armour pass's item effects and mind ward.
            if let Some(effects) =
                exa_game::item_effects::WornEffects::of_specials(&c.specials, stats.rules.0)
            {
                commands.entity(model).insert(effects);
            }
            if c.specials.mind_ward {
                commands.entity(model).insert(exa_ai::brain::MindWarded);
            }
            commands.entity(model).insert((
                exa_ai::roles::Roles::of_record(&c.record, placing.book),
                exa_ai::roles::Relations::default(),
                exa_ai::brain::Npc::of_record(&c.record, &mut roll),
                exa_ai::brain::CharacterId(c.record.id),
                exa_ai::combatant::Combatant::default(),
            ));
            if let Some(former) = exa_ai::roles::FormerLevel::of_origin(c.record.origin) {
                commands.entity(model).insert(former);
            }
            if physical {
                commands.entity(model).insert((
                    exa_ai::Mind::new(0.0),
                    exa_ai::Duellist::new(placing.player),
                ));
                insert_duel_powers(commands, model, &c.record, &c.specials);
            }
        }
        if let Some(built) = built.as_deref_mut() {
            built.push(model);
        }
        let count = by_race.entry(c.race).or_default();
        count.0 += 1;
        count.1 += usize::from(physical);
        spawned += 1;
    }
    info!(
        "{spawned} characters' bodies built in {:.0} ms",
        started.elapsed().as_secs_f32() * 1000.0
    );
    if !by_race.is_empty() {
        let line: Vec<String> = by_race
            .iter()
            .map(|(&byte, &(built, physical))| {
                let name = exa_formats::races::of_character(races, byte)
                    .map_or_else(|| format!("race {byte}"), |r| r.name.clone());
                format!("{name} {built} ({physical} physical)")
            })
            .collect();
        info!("bodies built per race: {}", line.join(", "));
    }
    (spawned, missing)
}

/// Spirit Form's body, as the original's builder makes it: a new record of
/// race byte 14 (the profession word 0xE00) at the asked point, built as a
/// level's character is and marked as the spirit of the caster, whose mind
/// runtime then hands it the player (`exa_game::mind::runtime`).
#[allow(clippy::too_many_arguments)]
fn spawn_spirit_bodies(
    mut commands: Commands,
    mut asked: MessageReader<exa_game::mind::runtime::SpiritBodyAsked>,
    game: Res<Game>,
    db: Option<Res<exa_ai::brain::RoleDatabase>>,
    story: Option<Res<exa_combat::StoryMode>>,
    mut cache: ResMut<ModelCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<exa_render::material::ExaMaterial>>,
    mut images: ResMut<Assets<Image>>,
    support: Option<Res<CompressedImageFormatSupport>>,
) {
    let asks: Vec<_> = asked.read().copied().collect();
    if asks.is_empty() {
        return;
    }
    let Some(db) = db else {
        warn!("spirit form: no role database, no spirit body");
        return;
    };
    let races = game
        .0
        .pack(PackKind::Resource)
        .and_then(|p| p.get("races.rdb"))
        .and_then(|b| exa_formats::races::parse(b).ok())
        .unwrap_or_default();
    let mut loader = ModelLoader {
        game: &game.0,
        cache: &mut cache,
        meshes: &mut meshes,
        materials: &mut materials,
        images: &mut images,
        bc_supported: model::bc_supported(support.as_deref()),
    };
    for ask in asks {
        let mut record = exa_formats::characters::CharacterRecord::reset();
        record.set_profession(exa_game::thaum::power::SPIRIT_RACE);
        let spirit = exa_world::PlacedCharacter {
            name: "Spirit".into(),
            position: ask.at,
            yaw: ask.yaw,
            dead: false,
            race: record.race,
            female: false,
            worn: Vec::new(),
            held: None,
            hands: [const { None }; exa_formats::characters::HANDS],
            record,
            encumbrance: 0.0,
            specials: Default::default(),
            pose: exa_formats::characters::SavedPose::None,
            motion: None,
            ai_home: None,
            powers: Vec::new(),
            fall: false,
        };
        let placing = Placing {
            races: &races,
            book: &db.book,
            player: ask.caster,
            story: story.as_deref().is_some_and(|s| s.0),
        };
        let mut built = Vec::new();
        spawn_placed_characters(
            &mut commands,
            &mut loader,
            &placing,
            std::slice::from_ref(&spirit),
            Some(&mut built),
        );
        for model in built {
            info!(
                "spirit form: the spirit body {model:?} (race byte {}) at {:?} for {:?}",
                spirit.race, ask.at, ask.caster
            );
            // The original settles the new body for 16 ticks once it is
            // in the scene, before the player is handed over, and disables
            // it down its body tree after: the spirit meets no other body,
            // but still the level.
            commands.entity(model).insert((
                exa_game::mind::runtime::SpiritOf { body: ask.caster },
                exa_game::limp::SettleWhenBuilt(exa_physics::body::PLACED_SETTLE),
                exa_game::limp::DisabledWhenBuilt,
            ));
        }
    }
}

/// The Summon's demon, as the original's activation makes it: the
/// character record its summon names (`demon a01`) read from the actor
/// templates with its own items, registered under a fresh character id
/// (one past the highest in the scene, a level-local id [guess: the
/// original's registry hands out the next free id]), built at the asked
/// point as a level's character is, and marked as its summoner's
/// (`exa_game::thaum::summon_live`, which then links it).
#[allow(clippy::too_many_arguments)]
fn spawn_summoned_demons(
    mut commands: Commands,
    mut asked: MessageReader<exa_game::thaum::summon_live::DemonAsked>,
    game: Res<Game>,
    db: Option<Res<exa_ai::brain::RoleDatabase>>,
    story: Option<Res<exa_combat::StoryMode>>,
    ids: Query<&exa_ai::brain::CharacterId>,
    players: Query<Entity, With<exa_game::player::PlayerBody>>,
    mut actors: Local<Option<exa_game::prelude::ActorTemplates>>,
    mut items: Local<Option<Vec<exa_formats::objdb::Item>>>,
    mut cache: ResMut<ModelCache>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<exa_render::material::ExaMaterial>>,
    mut images: ResMut<Assets<Image>>,
    support: Option<Res<CompressedImageFormatSupport>>,
) {
    let asks: Vec<_> = asked.read().copied().collect();
    if asks.is_empty() {
        return;
    }
    let Some(db) = db else {
        warn!("summon: no role database, no demon");
        return;
    };
    let races = game
        .0
        .pack(PackKind::Resource)
        .and_then(|p| p.get("races.rdb"))
        .and_then(|b| exa_formats::races::parse(b).ok())
        .unwrap_or_default();
    let actors = actors.get_or_insert_with(|| exa_game::prelude::ActorTemplates::load(&game));
    let items = items.get_or_insert_with(|| {
        game.0
            .pack(PackKind::Resource)
            .and_then(|p| p.get("objdb.rdb"))
            .and_then(|b| exa_formats::rdb::Database::parse(b).ok())
            .map(|db| exa_formats::objdb::items(&db))
            .unwrap_or_default()
    });
    let mut next_id = ids
        .iter()
        .map(|id| id.0 & exa_formats::characters::ID_MASK)
        .max()
        .unwrap_or(0)
        + 1;
    let mut loader = ModelLoader {
        game: &game.0,
        cache: &mut cache,
        meshes: &mut meshes,
        materials: &mut materials,
        images: &mut images,
        bc_supported: model::bc_supported(support.as_deref()),
    };
    for ask in asks {
        let Some(template) = actors.get(ask.record) else {
            warn!("summon: no actor template {:?}, no demon", ask.record);
            continue;
        };
        let mut record = template.clone();
        if record.name.is_empty() {
            record.name = ask.record.to_string();
        }
        record.id = exa_ai::roles::LOCAL_ID | next_id;
        next_id += 1;
        let own = actors.own_items(ask.record);
        let find = |id: u32| exa_game::prelude::template_item(own, items, id);
        let look = exa_world::record_look(&record, find);
        let demon = exa_world::PlacedCharacter {
            name: record.name.clone(),
            position: ask.at,
            yaw: ask.yaw,
            dead: false,
            race: record.race,
            female: record.female,
            worn: look.worn,
            held: look.held,
            hands: look.hands,
            encumbrance: exa_formats::encumbrance::of_record(&record, find),
            specials: exa_formats::encumbrance::WornSpecials::of_record(&record, find),
            record,
            pose: exa_formats::characters::SavedPose::None,
            motion: None,
            ai_home: None,
            powers: Vec::new(),
            fall: false,
        };
        let placing = Placing {
            races: &races,
            book: &db.book,
            player: players.iter().next().unwrap_or(ask.caster),
            story: story.as_deref().is_some_and(|s| s.0),
        };
        let mut built = Vec::new();
        spawn_placed_characters(
            &mut commands,
            &mut loader,
            &placing,
            std::slice::from_ref(&demon),
            Some(&mut built),
        );
        for model in built {
            info!(
                "summon: {} {model:?} (race byte {}, id {:#x}) built at {:?} m, yaw {:.3}, for {:?}",
                demon.name, demon.race, demon.record.id, ask.at, ask.yaw, ask.caster
            );
            commands
                .entity(model)
                .insert(exa_game::thaum::summon_live::Summoned { caster: ask.caster });
        }
    }
}

/// The shields `--shield` and `--opponent-shield` hang on the player and
/// on every duellist.
#[derive(Resource, Clone, Debug, Default)]
struct DebugShields {
    player: Option<exa_character::offhand::OffHeld>,
    opponent: Option<exa_character::offhand::OffHeld>,
}

/// Marks a body [`equip_debug_shields`] has seen.
#[derive(Component)]
struct DebugShielded;

/// Hangs the debug shields: the player's on the player's body, the
/// opponent's on each duellist (the debug duellist and the arena's), once
/// each, through the off-hand attach pass (`off hand: … as a Shield`). The
/// body's moveset becomes the plain shield's.
#[allow(clippy::type_complexity)]
fn equip_debug_shields(
    mut commands: Commands,
    shields: Option<Res<DebugShields>>,
    mut bodies: Query<
        (
            Entity,
            Has<exa_ai::Duellist>,
            Has<exa_game::player::PlayerBody>,
            Option<&mut exa_character::held::Hands>,
        ),
        (
            With<exa_combat::Fighter>,
            Without<DebugShielded>,
            Without<exa_character::offhand::OffHeld>,
        ),
    >,
) {
    let Some(shields) = shields else { return };
    for (entity, duellist, player, hands) in &mut bodies {
        let shield = match (duellist, player) {
            (true, _) => shields.opponent.clone(),
            (_, true) => shields.player.clone(),
            _ => continue,
        };
        commands.entity(entity).insert(DebugShielded);
        let Some(shield) = shield else { continue };
        info!(
            "debug shield: {} hung on the {} {entity:?}",
            shield.model,
            if player { "player" } else { "duellist" }
        );
        if let Some(mut hands) = hands {
            hands.shield = Some(exa_character::held::ShieldStyle::Plain);
        }
        commands.entity(entity).insert(shield);
    }
}

/// `--shield` and `--opponent-shield`: the off-hand shield an object
/// model names, held unflipped. A shield item of the object database whose
/// model is that name (case aside) gives its record; a model of
/// `Objects.rpk` no item names takes the first loadable shield item's
/// record. `any` is the first shield item whose model `Objects.rpk` holds
/// (several shield items name models the packs lack). Logs what it picks,
/// or why it picks none.
fn debug_shield(
    game: &Game,
    items: &[exa_formats::objdb::Item],
    asked: &str,
) -> Option<exa_character::offhand::OffHeld> {
    let objects = game.0.pack(PackKind::Objects);
    let loads = |model: &str| !model.is_empty() && objects.is_some_and(|p| p.get(model).is_some());
    let shields = || items.iter().filter(|item| item.shield.is_some());
    let named = shields().find(|item| asked != "any" && item.model.eq_ignore_ascii_case(asked));
    let first = shields().find(|item| loads(&item.model));
    let (model, item) = match (named, first) {
        (Some(item), _) if loads(&item.model) => (item.model.clone(), item),
        (Some(item), _) => {
            warn!(
                "shield item {} ({}) names model {}, which Objects.rpk lacks: no debug shield",
                item.name, item.id, item.model
            );
            return None;
        }
        (None, Some(item)) if asked == "any" => (item.model.clone(), item),
        (None, Some(item)) if loads(asked) => (asked.to_string(), item),
        _ => {
            let known: Vec<&str> = shields()
                .filter(|i| loads(&i.model))
                .map(|i| i.model.as_str())
                .collect();
            warn!(
                "no loadable shield {asked} ({} objects, {} shield items; loadable: {known:?}): \
                 no debug shield",
                items.len(),
                shields().count()
            );
            return None;
        }
    };
    info!(
        "debug shield: model {model}, record of {} ({})",
        item.name, item.id
    );
    Some(exa_character::offhand::OffHeld {
        model,
        weapon: None,
        shield: item.shield,
        flip: false,
        kind: exa_character::offhand::OffKind::Shield,
    })
}

#[cfg(test)]
mod kinesis_pick_tests {
    use super::*;
    use bevy::math::Affine3A;
    use exa_game::thaum::kinesis_live::{KinesisPickHook, KinesisPicked};
    use exa_physics::body::RigidPart;
    use exa_physics::prop::{PendingProp, PropPlugin};

    #[test]
    fn the_nearest_prop_within_reach_is_picked() {
        let mut world = World::new();
        let (a, b, c) = (
            world.spawn_empty().id(),
            world.spawn_empty().id(),
            world.spawn_empty().id(),
        );
        let bodies = [
            (a, Vec3::new(3.0, 0.0, 0.0)),
            (b, Vec3::new(0.0, 1.0, 1.0)),
            (c, Vec3::new(9.0, 0.0, 0.0)),
        ];
        let (got, d) = nearest_prop(Vec3::ZERO, bodies.into_iter()).unwrap();
        assert_eq!(got, b);
        assert!((d - 2f32.sqrt()).abs() < 1e-6);
        assert!(nearest_prop(Vec3::ZERO, [(c, Vec3::X * 9.0)].into_iter()).is_none());
    }

    fn crate_part(entity: Entity) -> RigidPart {
        RigidPart {
            entity,
            parent: None,
            world: Affine3A::IDENTITY,
            rest: [
                Vec3::new(-0.2, 0.0, -0.2),
                Vec3::new(0.2, 0.0, -0.2),
                Vec3::new(0.0, 0.0, 0.2),
                Vec3::new(0.0, 0.4, 0.0),
            ],
            point_masses: [4.0; 4],
            parent_world: Affine3A::IDENTITY,
            mobility: 1.0,
            spheres: vec![(Vec3::new(0.0, 0.2, 0.0), 0.2)],
            origin: Vec3::ZERO,
            links: Vec::new(),
            mesh: None,
            triangles: None,
        }
    }

    /// The pick waits past its frame until the kinesis runs, then hands it
    /// the prop once.
    #[test]
    fn the_pick_waits_for_the_kinesis_and_fires_once() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, PropPlugin))
            .insert_resource(exa_physics::Physics::default())
            .insert_resource(Options {
                kinesis_pick: Some(2),
                ..Options::default()
            })
            .init_resource::<KinesisPickHook>()
            .add_message::<KinesisPicked>()
            .init_resource::<Seen>()
            .add_systems(Update, (kinesis_pick_at_frame, see).chain());
        app.world_mut()
            .spawn((exa_game::player::Player, Transform::default()));
        let prop = app
            .world_mut()
            .spawn(Transform::from_xyz(1.0, 0.0, 0.0))
            .id();
        app.world_mut()
            .entity_mut(prop)
            .insert(PendingProp(vec![crate_part(prop)]));
        let caster = app.world_mut().spawn_empty().id();
        let picked = |app: &mut App| std::mem::take(&mut app.world_mut().resource_mut::<Seen>().0);
        for _ in 0..5 {
            app.update();
            assert!(picked(&mut app).is_empty(), "no kinesis runs yet");
        }
        app.world_mut().resource_mut::<KinesisPickHook>().0 = Some(caster);
        app.update();
        assert_eq!(
            picked(&mut app),
            vec![KinesisPicked {
                caster,
                body: Some(prop)
            }]
        );
        for _ in 0..3 {
            app.update();
        }
        assert!(picked(&mut app).is_empty(), "the pick fires once");
    }

    #[derive(Resource, Default)]
    struct Seen(Vec<KinesisPicked>);

    fn see(mut reader: MessageReader<KinesisPicked>, mut seen: ResMut<Seen>) {
        seen.0.extend(reader.read().copied());
    }
}

#[cfg(test)]
mod placement_tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use exa_game::limp::FrameHeight;
    use exa_physics::body::{PLACED_SETTLE, Ragdoll};

    /// The save landing's frame height.
    const LANDING: FrameHeight = FrameHeight::Target(0.0);

    /// A door's arrival is the save landing: the body's stance clip starts
    /// again with no blend or capture, its condition word and flags clear,
    /// and the pelvis goes to 108.18 − 11.1 × the record's height plus 5 cm
    /// (13 cm in combat mode) over the probed floor.
    #[test]
    fn a_doors_arrival_lands_the_player_with_the_landings_word_and_lift() {
        let mut world = World::new();
        world.spawn((exa_game::player::Player, Transform::default()));
        let mut anim = exa_anim::Animator::new("Unarmed", "Walk");
        anim.capture = None;
        let mut flags = exa_combat::StateFlags::NONE;
        flags.0 = 0x20;
        let body = world
            .spawn((
                exa_game::player::PlayerBody::new(0.0),
                Transform::default(),
                Ragdoll::new(&[]),
                anim,
                exa_combat::stance::Stance::CombatIdle,
                exa_combat::Condition(0x300),
                flags,
            ))
            .id();
        let floor = Vec3::new(3.0, 0.4, -2.0);
        world
            .run_system_once_with(
                place_player_in_step,
                (
                    floor,
                    Vec3::ZERO,
                    0.7,
                    0,
                    FrameHeight::Over(0.0),
                    true,
                    None,
                ),
            )
            .unwrap();
        let asked = *world.get::<exa_game::limp::LivingPlacement>(body).unwrap();
        // No fighter: the height word is 0, so 108.18 + 5.
        assert_eq!(asked.height, FrameHeight::Over(108.18 + 5.0));
        assert_eq!(asked.frame.translation.y, 0.4);
        assert!(asked.replace_held);
        let anim = world.get::<exa_anim::Animator>(body).unwrap();
        assert_eq!(anim.action, "Cmbt - Idle");
        assert!(anim.looping && anim.capture.is_none() && anim.pending.is_none());
        assert_eq!(
            *world.get::<exa_combat::Condition>(body).unwrap(),
            exa_combat::Condition::NORMAL
        );
        assert_eq!(
            *world.get::<exa_combat::StateFlags>(body).unwrap(),
            exa_combat::StateFlags::NONE
        );
        // In combat mode the lift is 13 cm.
        world
            .get_mut::<exa_game::player::PlayerBody>(body)
            .unwrap()
            .set_combat(true);
        world
            .run_system_once_with(
                place_player_in_step,
                (
                    floor,
                    Vec3::ZERO,
                    0.7,
                    0,
                    FrameHeight::Over(0.0),
                    true,
                    None,
                ),
            )
            .unwrap();
        let asked = *world.get::<exa_game::limp::LivingPlacement>(body).unwrap();
        assert_eq!(asked.height, FrameHeight::Over(108.18 + 13.0));
        assert_eq!(
            exa_game::save_level::landing_target(1.0),
            (108.18f64 - 11.1) as f32
        );
    }

    /// The step's placement gives the player's body the settling it was
    /// asked for (the story respawn's 16) and leaves it alone when none
    /// was asked (every other placement).
    #[test]
    fn a_respawn_placement_settles_the_players_body() {
        let mut world = World::new();
        world.spawn((exa_game::player::Player, Transform::default()));
        let body = world
            .spawn((
                exa_game::player::PlayerBody::new(0.0),
                Transform::default(),
                Ragdoll::new(&[]),
            ))
            .id();
        world
            .run_system_once_with(
                place_player_in_step,
                (Vec3::X, Vec3::ZERO, 0.0, 0, LANDING, false, None),
            )
            .unwrap();
        assert_eq!(world.get::<Ragdoll>(body).unwrap().settling(), 0);
        world
            .run_system_once_with(
                place_player_in_step,
                (
                    Vec3::X,
                    Vec3::X,
                    0.5,
                    PLACED_SETTLE,
                    FrameHeight::Given,
                    false,
                    None,
                ),
            )
            .unwrap();
        assert_eq!(world.get::<Ragdoll>(body).unwrap().settling(), 16);
    }

    /// The step's placement asks the living placement of the player's body
    /// at the probed feet, facing the placement's yaw, the pelvis at the
    /// pose's pelvis target over them; the held items are re-placed after
    /// it unless the body settles (the story respawn's placement).
    #[test]
    fn the_step_placement_puts_the_players_body_living() {
        let mut world = World::new();
        world.spawn((exa_game::player::Player, Transform::default()));
        let body = world
            .spawn((
                exa_game::player::PlayerBody::new(0.0),
                Transform::default(),
                Ragdoll::new(&[]),
            ))
            .id();
        let at = Vec3::new(3.0, 0.4, -2.0);
        world
            .run_system_once_with(
                place_player_in_step,
                (at, Vec3::ZERO, 0.7, 0, LANDING, false, None),
            )
            .unwrap();
        let asked = *world
            .get::<exa_game::limp::LivingPlacement>(body)
            .expect("the body is placed");
        assert_eq!(asked, exa_game::limp::LivingPlacement::at(at, 0.7, LANDING));
        assert!(asked.replace_held);
        // The respawn's placement at its portal: the frame's height is the
        // pelvis's, with no re-place after its settling.
        world
            .run_system_once_with(
                place_player_in_step,
                (
                    at,
                    Vec3::ZERO,
                    0.7,
                    PLACED_SETTLE,
                    FrameHeight::Given,
                    false,
                    None,
                ),
            )
            .unwrap();
        let asked = world.get::<exa_game::limp::LivingPlacement>(body).unwrap();
        assert!(!asked.replace_held);
        assert_eq!(asked.height, FrameHeight::Given);
        // A practice fight's: the stand height over the origin.
        world
            .run_system_once_with(
                place_player_in_step,
                (
                    at.with_y(0.0),
                    Vec3::ZERO,
                    0.7,
                    0,
                    FrameHeight::Stand,
                    false,
                    None,
                ),
            )
            .unwrap();
        let asked = world.get::<exa_game::limp::LivingPlacement>(body).unwrap();
        assert_eq!(asked.height, FrameHeight::Stand);
        assert_eq!(asked.frame.translation.y, 0.0);
    }

    /// The story continue's exit nudge places the player as the original's
    /// nudge does: the root at the nudged point (no grid: the probed feet
    /// stand in for the walkable point) and the body on the ground by the
    /// leg snap over the static meshes only, facing the placement's yaw;
    /// no living placement.
    #[test]
    fn the_exit_nudge_places_the_player_on_the_static_ground() {
        let mut world = World::new();
        let root = world
            .spawn((exa_game::player::Player, Transform::default()))
            .id();
        let body = world
            .spawn((
                exa_game::player::PlayerBody::new(0.0),
                Transform::default(),
                Ragdoll::new(&[]),
            ))
            .id();
        let feet = Vec3::new(3.0, 0.4, -2.0);
        world
            .run_system_once_with(
                place_player_in_step,
                (
                    feet,
                    Vec3::ZERO,
                    0.7,
                    0,
                    LANDING,
                    false,
                    Some(feet.with_y(1.2)),
                ),
            )
            .unwrap();
        assert!(world.get::<exa_game::limp::LivingPlacement>(body).is_none());
        let asked = *world
            .get::<exa_game::limp::GroundPlacement>(body)
            .expect("the nudged body is placed on the ground");
        assert!(asked.statics && !asked.held);
        assert_eq!(asked.floor, 0.4);
        assert_eq!(asked.yaw, Some(0.7));
        assert_eq!(asked.at, Some(feet));
        assert_eq!(world.get::<Transform>(root).unwrap().translation, feet);
    }
}

/// The `--weapon` held, built from `--weapon-seeds` when given (a factory
/// weapon's paint seeds and quality, as an item's weapon record has them).
fn wielded(options: &crate::Options, model: &str) -> exa_character::Wielded {
    let mut held = exa_character::Wielded::model(model.to_string());
    if let Some((seeds, quality)) = options.weapon_seeds {
        // Held with the plain sword's class word (0x11), as a factory
        // weapon without a record is.
        held.weapon = Some(exa_formats::objdb::Weapon {
            flags: 0x11,
            seeds,
            quality,
            ..Default::default()
        });
    }
    held
}
