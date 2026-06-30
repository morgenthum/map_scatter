use std::f32::consts::{FRAC_PI_2, TAU};
use std::fs;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use bevy::asset::{LoadState, RecursiveDependencyLoadState};
use bevy::camera::Exposure;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::gltf::GltfAssetLabel;
use bevy::light::{
    atmosphere::ScatteringMedium, light_consts::lux, Atmosphere, AtmosphereEnvironmentMapLight,
    GlobalAmbientLight, SunDisk,
};
use bevy::pbr::{AtmosphereMode, AtmosphereSettings, DistanceFog, FogFalloff};
use bevy::post_process::bloom::Bloom;
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use bevy::text::FontSize;
use bevy::world_serialization::{WorldAsset, WorldAssetRoot};
use bevy_map_scatter::prelude::*;
use glam::Vec2 as ScatterVec2;

const CHUNK_SIZE: Vec2 = Vec2::new(180.0, 180.0);
const VIEW_RADIUS: IVec2 = IVec2::new(1, 4);
const STREAM_FOCUS_Y: f32 = 430.0;
const TRAIL_SPEED: f32 = 34.0;

const PATH_HALF_WIDTH: f32 = 4.8;
const PATH_EDGE_WIDTH: f32 = 20.0;
const FOREST_FULL_WIDTH: f32 = 62.0;
const PATH_SEGMENT_LENGTH: f32 = 13.5;

const CAMERA_DISTANCE: f32 = 34.0;
const CAMERA_HEIGHT: f32 = 3.2;
const CAMERA_LOOK_AHEAD: f32 = 44.0;
const CAMERA_LOOK_HEIGHT: f32 = 2.2;
const FOG_VISIBILITY: f32 = 420.0;
const PATH_VISUAL_BACK_DISTANCE: f32 = PATH_SEGMENT_LENGTH * 5.0;
const PATH_VISUAL_SEGMENT_COUNT: i32 = 30;

#[derive(Component)]
struct TrailAnchor {
    distance: f32,
}

#[derive(Resource)]
struct ForestVisuals {
    ground_mesh: Handle<Mesh>,
    ground_material: Handle<StandardMaterial>,
    models: ForestModelSet,
}

#[derive(Resource)]
struct ForestAssetHandles {
    plan: Handle<ScatterPlanAsset>,
    model_scenes: Vec<Handle<WorldAsset>>,
}

#[derive(Resource, Default)]
struct ForestLoadingState {
    dismissed: bool,
}

#[derive(Component)]
struct ForestLoadingScreen;

#[derive(Component)]
struct ForestLoadingText;

#[derive(Component)]
struct ForestStatsText;

#[derive(Component)]
struct TrailPathSegment {
    index: i32,
}

struct ForestModelSet {
    trees: Vec<ModelProfile>,
    pines: Vec<ModelProfile>,
    twisted_trees: Vec<ModelProfile>,
    bushes: Vec<ModelProfile>,
    ferns: Vec<ModelProfile>,
    plants: Vec<ModelProfile>,
    plant_bigs: Vec<ModelProfile>,
    rocks: Vec<ModelProfile>,
    flowers: Vec<ModelProfile>,
    mushrooms: Vec<ModelProfile>,
    grasses: Vec<ModelProfile>,
    clovers: Vec<ModelProfile>,
    path_stones: Vec<ModelProfile>,
}

#[derive(Clone)]
struct ModelProfile {
    scene: Handle<WorldAsset>,
    scale: Vec2,
    base_lift: f32,
    height_jitter: Vec2,
    max_tilt: f32,
}

struct TrailTexture;

fn main() {
    App::new()
        .insert_resource(ClearColor(Color::srgb(0.66, 0.82, 0.94)))
        .insert_resource(GlobalAmbientLight::NONE)
        .init_resource::<ForestLoadingState>()
        .add_plugins(DefaultPlugins)
        .add_plugins(MapScatterPlugin)
        .add_plugins(MapScatterStreamingPlugin)
        .add_systems(Startup, (setup, spawn_forest_ui))
        .add_observer(attach_forest_visual)
        .add_systems(
            Update,
            (move_anchor, update_trail_path_visuals, follow_camera).chain(),
        )
        .add_systems(
            Update,
            (
                spawn_chunk_ground,
                capture_forest_screenshot,
                update_loading_screen,
                update_forest_stats,
            ),
        )
        .run();
}

fn setup(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut scattering_mediums: ResMut<Assets<ScatteringMedium>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut registry: ResMut<ScatterTextureRegistry>,
) {
    let mut textures = TextureRegistry::new();
    textures.register("trail", TrailTexture);
    *registry = ScatterTextureRegistry(Arc::new(textures));

    let earth_medium = scattering_mediums.add(ScatteringMedium::earth(256, 128));
    let atmosphere = Atmosphere::earth(earth_medium);
    let atmosphere_center = -Vec3::Z * atmosphere.inner_radius;
    commands.spawn((
        atmosphere,
        GlobalTransform::from_translation(atmosphere_center),
    ));

    commands.spawn((
        Camera3d::default(),
        AtmosphereSettings {
            rendering_method: AtmosphereMode::LookupTexture,
            ..Default::default()
        },
        AtmosphereEnvironmentMapLight {
            intensity: 0.9,
            size: UVec2::new(256, 256),
            ..Default::default()
        },
        Exposure { ev100: 13.0 },
        Tonemapping::AcesFitted,
        Bloom::NATURAL,
        DistanceFog {
            color: Color::srgb(0.70, 0.82, 0.76),
            falloff: FogFalloff::from_visibility_squared(FOG_VISIBILITY),
            ..Default::default()
        },
        Transform::from_translation(Vec3::new(0.0, -CAMERA_DISTANCE, CAMERA_HEIGHT)).looking_at(
            Vec3::new(0.0, CAMERA_LOOK_AHEAD, CAMERA_LOOK_HEIGHT),
            Vec3::Z,
        ),
    ));

    commands.spawn((
        DirectionalLight {
            illuminance: lux::RAW_SUNLIGHT,
            color: Color::srgb(1.0, 0.93, 0.82),
            shadow_maps_enabled: true,
            ..Default::default()
        },
        SunDisk::EARTH,
        Transform::from_translation(Vec3::new(-70.0, 260.0, 46.0)).looking_at(Vec3::ZERO, Vec3::Z),
    ));

    let ground_mesh = meshes.add(Mesh::from(Cuboid::new(CHUNK_SIZE.x, CHUNK_SIZE.y, 0.08)));
    let path_mesh = meshes.add(Mesh::from(Cuboid::new(
        PATH_HALF_WIDTH * 2.05,
        PATH_SEGMENT_LENGTH * 1.35,
        0.06,
    )));

    let ground_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.19, 0.34, 0.19),
        perceptual_roughness: 0.96,
        ..Default::default()
    });
    let path_material = materials.add(StandardMaterial {
        base_color: Color::srgb(0.38, 0.30, 0.22),
        perceptual_roughness: 0.98,
        ..Default::default()
    });

    for index in 0..PATH_VISUAL_SEGMENT_COUNT {
        commands.spawn((
            Name::new("forest trail strip"),
            Mesh3d(path_mesh.clone()),
            MeshMaterial3d(path_material.clone()),
            TrailPathSegment { index },
            Transform::default(),
        ));
    }

    let models = ForestModelSet::load(&asset_server);
    let model_scenes = models.scene_handles();

    commands.insert_resource(ForestVisuals {
        ground_mesh,
        ground_material,
        models,
    });

    let plan = asset_server.load("forest-trail.scatter");
    commands.insert_resource(ForestAssetHandles {
        plan: plan.clone(),
        model_scenes,
    });

    commands.spawn((
        TrailAnchor { distance: 0.0 },
        Transform::from_translation(trail_position(0.0)),
        ScatterStreamSettings::new(plan, CHUNK_SIZE, VIEW_RADIUS, 193)
            .with_focus_offset(Vec2::new(0.0, STREAM_FOCUS_Y))
            .with_raster_cell_size(2.0)
            .with_grid_halo(3)
            .with_max_new_chunks_per_frame(3),
    ));
}

fn spawn_forest_ui(mut commands: Commands) {
    commands.spawn((
        Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            ..default()
        },
        children![
            (
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Percent(100.0),
                    height: Val::Percent(100.0),
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    padding: UiRect::all(Val::Px(24.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.02, 0.05, 0.03, 0.84)),
                ZIndex(0),
                ForestLoadingScreen,
                children![(
                    Text::new(
                        "Streaming Forest Trail\nLoading assets 0/0 | chunks 0 | placements 0"
                    ),
                    TextFont {
                        font_size: FontSize::Px(20.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.91, 0.98, 0.89)),
                    ForestLoadingText,
                )],
            ),
            (
                Node {
                    position_type: PositionType::Absolute,
                    left: Val::Px(16.0),
                    top: Val::Px(12.0),
                    padding: UiRect::all(Val::Px(9.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.02, 0.05, 0.03, 0.78)),
                ZIndex(1),
                children![(
                    Text::new("chunks -- | placements -- | canopy -- | understory -- | details --"),
                    TextFont {
                        font_size: FontSize::Px(13.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.87, 0.95, 0.84)),
                    ForestStatsText,
                )],
            ),
            (
                Node {
                    position_type: PositionType::Absolute,
                    right: Val::Px(16.0),
                    bottom: Val::Px(12.0),
                    padding: UiRect::all(Val::Px(8.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.02, 0.05, 0.03, 0.62)),
                ZIndex(1),
                children![(
                    Text::new("Models: Quaternius (CC0) via Poly Pizza"),
                    TextFont {
                        font_size: FontSize::Px(12.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.82, 0.90, 0.78)),
                )],
            ),
        ],
    ));
}

fn update_loading_screen(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    handles: Option<Res<ForestAssetHandles>>,
    chunks: Query<&ScatterStreamChunk>,
    placements: Query<&ScatterStreamPlacement>,
    mut loading_state: ResMut<ForestLoadingState>,
    loading_screen: Query<Entity, With<ForestLoadingScreen>>,
    mut text: Query<&mut Text, With<ForestLoadingText>>,
) {
    if loading_state.dismissed {
        return;
    }

    let chunk_count = chunks.iter().len();
    let placement_count = placements.iter().len();
    let Some(handles) = handles else {
        set_loading_text(
            &mut text,
            format!(
                "Streaming Forest Trail\nPreparing stream | chunks {chunk_count} | placements {placement_count}"
            ),
        );
        return;
    };

    let plan_state = asset_server.load_state(handles.plan.id());
    let plan_loaded = matches!(plan_state, LoadState::Loaded);
    let plan_failed = matches!(plan_state, LoadState::Failed(_));

    let mut loaded_models = 0;
    let mut failed_models = 0;
    for handle in &handles.model_scenes {
        let load_state = asset_server.load_state(handle.id());
        let dependency_state = asset_server.recursive_dependency_load_state(handle.id());
        if matches!(load_state, LoadState::Failed(_))
            || matches!(dependency_state, RecursiveDependencyLoadState::Failed(_))
        {
            failed_models += 1;
        } else if matches!(load_state, LoadState::Loaded)
            && matches!(dependency_state, RecursiveDependencyLoadState::Loaded)
        {
            loaded_models += 1;
        }
    }

    let total_assets = handles.model_scenes.len() + 1;
    let loaded_assets = loaded_models + usize::from(plan_loaded);
    let asset_failed = plan_failed || failed_models > 0;

    if asset_failed {
        set_loading_text(
            &mut text,
            format!(
                "Streaming Forest Trail\nAsset load error | loaded {loaded_assets}/{total_assets} | chunks {chunk_count} | placements {placement_count}"
            ),
        );
        return;
    }

    let populated = chunk_count >= 3 && placement_count >= 100;
    let ready = plan_loaded && loaded_models == handles.model_scenes.len() && populated;

    if ready {
        loading_state.dismissed = true;
        for entity in loading_screen.iter() {
            commands.entity(entity).despawn();
        }
        return;
    }

    set_loading_text(
        &mut text,
        format!(
            "Streaming Forest Trail\nLoading assets {loaded_assets}/{total_assets} | chunks {chunk_count} | placements {placement_count}"
        ),
    );
}

fn update_forest_stats(
    chunks: Query<&ScatterStreamChunk>,
    placements: Query<&ScatterStreamPlacement>,
    mut text: Query<&mut Text, With<ForestStatsText>>,
) {
    let Ok(mut text) = text.single_mut() else {
        return;
    };

    let mut canopy = 0;
    let mut understory = 0;
    let mut details = 0;
    for placement in placements.iter() {
        match placement.kind_id.as_str() {
            "tree" | "pine" | "twisted_tree" => canopy += 1,
            "bush" | "fern" | "plant" | "plant_big" => understory += 1,
            "grass" | "clover" | "flower" | "mushroom" | "rock" => details += 1,
            _ => {}
        }
    }

    let chunk_count = chunks.iter().len();
    let placement_count = placements.iter().len();

    text.0 = format!(
        "chunks {chunk_count} | placements {placement_count} | canopy {canopy} | understory {understory} | details {details}"
    );
}

fn set_loading_text(query: &mut Query<&mut Text, With<ForestLoadingText>>, value: String) {
    let Ok(mut text) = query.single_mut() else {
        return;
    };
    text.0 = value;
}

fn capture_forest_screenshot(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut counter: Local<u32>,
) {
    if !keys.just_pressed(KeyCode::F12) {
        return;
    }

    if let Err(error) = fs::create_dir_all("screenshots") {
        error!("Cannot create screenshot directory: {error}");
        return;
    }

    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0);
    let path = format!("screenshots/forest-trail-{timestamp}-{:03}.png", *counter);
    *counter += 1;

    info!("Saving forest trail screenshot to {path}");
    commands
        .spawn(Screenshot::primary_window())
        .observe(save_to_disk(path));
}

fn move_anchor(time: Res<Time>, mut anchor: Query<(&mut TrailAnchor, &mut Transform)>) {
    let Ok((mut anchor, mut transform)) = anchor.single_mut() else {
        return;
    };

    anchor.distance += TRAIL_SPEED * time.delta_secs();
    transform.translation = trail_position(anchor.distance);
}

fn follow_camera(
    anchor: Query<&TrailAnchor>,
    mut camera: Query<&mut Transform, (With<Camera>, Without<TrailAnchor>)>,
) {
    let (Ok(anchor), Ok(mut camera)) = (anchor.single(), camera.single_mut()) else {
        return;
    };

    let position = trail_position(anchor.distance);
    let tangent = trail_tangent(anchor.distance);
    camera.translation = position - tangent * CAMERA_DISTANCE + Vec3::Z * CAMERA_HEIGHT;
    camera.look_at(
        position + tangent * CAMERA_LOOK_AHEAD + Vec3::Z * CAMERA_LOOK_HEIGHT,
        Vec3::Z,
    );
}

fn update_trail_path_visuals(
    anchor: Query<&TrailAnchor>,
    mut segments: Query<(&TrailPathSegment, &mut Transform)>,
) {
    let Ok(anchor) = anchor.single() else {
        return;
    };

    let base_y = ((anchor.distance - PATH_VISUAL_BACK_DISTANCE) / PATH_SEGMENT_LENGTH).floor()
        * PATH_SEGMENT_LENGTH;
    for (segment, mut transform) in segments.iter_mut() {
        let y = base_y + segment.index as f32 * PATH_SEGMENT_LENGTH;
        let tangent = trail_tangent(y);
        transform.translation = Vec3::new(trail_center_x(y), y, -0.026);
        transform.rotation = Quat::from_rotation_z(-tangent.x.atan2(tangent.y));
    }
}

fn spawn_chunk_ground(
    mut commands: Commands,
    visuals: Res<ForestVisuals>,
    chunks: Query<Entity, Added<ScatterStreamChunk>>,
) {
    for entity in chunks.iter() {
        commands.entity(entity).with_children(|parent| {
            parent.spawn((
                Name::new("forest ground tile"),
                Mesh3d(visuals.ground_mesh.clone()),
                MeshMaterial3d(visuals.ground_material.clone()),
                Transform::from_translation(Vec3::new(0.0, 0.0, -0.045)),
            ));
        });
    }
}

fn attach_forest_visual(
    event: On<ScatterStreamPlaced>,
    mut commands: Commands,
    visuals: Res<ForestVisuals>,
    mut transforms: Query<&mut Transform>,
) {
    let Ok(mut transform) = transforms.get_mut(event.entity) else {
        return;
    };

    let world = Vec2::new(event.placement.position.x, event.placement.position.y);
    let Some(profile) = visuals
        .models
        .profile_for(event.placement.kind_id.as_str(), world)
    else {
        return;
    };

    let scale = lerp(
        profile.scale.x,
        profile.scale.y,
        hash01(hash_vec2(world, 100)),
    );
    let yaw = hash01(hash_vec2(world, 101)) * TAU;
    let tilt_angle = lerp(
        -profile.max_tilt,
        profile.max_tilt,
        hash01(hash_vec2(world, 102)),
    );
    let tilt_axis_angle = hash01(hash_vec2(world, 103)) * TAU;
    let tilt_axis = Vec3::new(tilt_axis_angle.cos(), tilt_axis_angle.sin(), 0.0);
    let height = lerp(
        profile.height_jitter.x,
        profile.height_jitter.y,
        hash01(hash_vec2(world, 104)),
    );

    transform.scale = Vec3::splat(scale);
    transform.translation.z = profile.base_lift * scale + height;
    transform.rotation = Quat::from_axis_angle(tilt_axis, tilt_angle)
        * Quat::from_rotation_z(yaw)
        * Quat::from_rotation_x(FRAC_PI_2);

    commands.entity(event.entity).insert((
        Name::new(format!("forest {}", event.placement.kind_id)),
        WorldAssetRoot(profile.scene.clone()),
    ));
}

impl ForestModelSet {
    fn load(asset_server: &AssetServer) -> Self {
        Self {
            trees: vec![
                model(
                    asset_server,
                    "forest-trail/models/tree_01.glb#Scene0",
                    Vec2::new(1.0, 1.45),
                    0.243,
                    Vec2::new(-0.02, 0.08),
                    0.045,
                ),
                model(
                    asset_server,
                    "forest-trail/models/tree_02.glb#Scene0",
                    Vec2::new(1.05, 1.55),
                    0.243,
                    Vec2::new(-0.02, 0.08),
                    0.045,
                ),
            ],
            pines: vec![model(
                asset_server,
                "forest-trail/models/pine_01.glb#Scene0",
                Vec2::new(1.25, 1.85),
                0.235,
                Vec2::new(-0.02, 0.06),
                0.04,
            )],
            twisted_trees: vec![model(
                asset_server,
                "forest-trail/models/twisted_tree_01.glb#Scene0",
                Vec2::new(0.58, 0.92),
                0.201,
                Vec2::new(-0.01, 0.07),
                0.035,
            )],
            bushes: vec![
                model(
                    asset_server,
                    "forest-trail/models/bush_01.glb#Scene0",
                    Vec2::new(1.8, 3.1),
                    0.235,
                    Vec2::new(-0.04, 0.04),
                    0.08,
                ),
                model(
                    asset_server,
                    "forest-trail/models/bush_flowers_01.glb#Scene0",
                    Vec2::new(1.7, 2.8),
                    0.235,
                    Vec2::new(-0.04, 0.04),
                    0.08,
                ),
            ],
            ferns: vec![model(
                asset_server,
                "forest-trail/models/fern_01.glb#Scene0",
                Vec2::new(0.38, 0.72),
                0.110,
                Vec2::new(-0.070, -0.040),
                0.015,
            )],
            plants: vec![
                model(
                    asset_server,
                    "forest-trail/models/plant_01.glb#Scene0",
                    Vec2::new(3.0, 5.4),
                    -0.079,
                    Vec2::new(-0.03, 0.03),
                    0.08,
                ),
                model(
                    asset_server,
                    "forest-trail/models/plant_02.glb#Scene0",
                    Vec2::new(3.2, 5.8),
                    -0.079,
                    Vec2::new(-0.035, 0.02),
                    0.06,
                ),
            ],
            plant_bigs: vec![model(
                asset_server,
                "forest-trail/models/plant_big_01.glb#Scene0",
                Vec2::new(3.2, 5.6),
                -0.050,
                Vec2::new(-0.03, 0.03),
                0.08,
            )],
            rocks: vec![
                model(
                    asset_server,
                    "forest-trail/models/rock_medium_01.glb#Scene0",
                    Vec2::new(0.55, 1.15),
                    0.051,
                    Vec2::new(-0.045, -0.010),
                    0.06,
                ),
                model(
                    asset_server,
                    "forest-trail/models/pebble_round_01.glb#Scene0",
                    Vec2::new(2.2, 3.8),
                    0.008,
                    Vec2::new(-0.025, -0.004),
                    0.06,
                ),
            ],
            flowers: vec![
                model(
                    asset_server,
                    "forest-trail/models/flower_group_01.glb#Scene0",
                    Vec2::new(0.55, 1.05),
                    0.035,
                    Vec2::new(-0.02, 0.04),
                    0.10,
                ),
                model(
                    asset_server,
                    "forest-trail/models/flower_single_01.glb#Scene0",
                    Vec2::new(0.65, 1.2),
                    0.018,
                    Vec2::new(-0.02, 0.04),
                    0.10,
                ),
            ],
            mushrooms: vec![
                model(
                    asset_server,
                    "forest-trail/models/mushroom_01.glb#Scene0",
                    Vec2::new(1.4, 2.8),
                    0.017,
                    Vec2::new(-0.02, 0.035),
                    0.12,
                ),
                model(
                    asset_server,
                    "forest-trail/models/mushroom_laetiporus_01.glb#Scene0",
                    Vec2::new(0.95, 1.8),
                    0.160,
                    Vec2::new(-0.02, 0.035),
                    0.12,
                ),
            ],
            grasses: vec![
                model(
                    asset_server,
                    "forest-trail/models/grass_01.glb#Scene0",
                    Vec2::new(0.95, 1.65),
                    0.022,
                    Vec2::new(-0.025, 0.0),
                    0.06,
                ),
                model(
                    asset_server,
                    "forest-trail/models/grass_wispy_01.glb#Scene0",
                    Vec2::new(0.95, 1.75),
                    0.086,
                    Vec2::new(-0.025, 0.0),
                    0.06,
                ),
                model(
                    asset_server,
                    "forest-trail/models/grass_wispy_02.glb#Scene0",
                    Vec2::new(0.82, 1.48),
                    0.036,
                    Vec2::new(-0.025, 0.0),
                    0.06,
                ),
                model(
                    asset_server,
                    "forest-trail/models/tall_grass_01.glb#Scene0",
                    Vec2::new(0.75, 1.4),
                    0.031,
                    Vec2::new(-0.025, 0.0),
                    0.06,
                ),
            ],
            clovers: vec![
                model(
                    asset_server,
                    "forest-trail/models/clover_01.glb#Scene0",
                    Vec2::new(0.85, 1.55),
                    0.013,
                    Vec2::new(-0.018, 0.0),
                    0.035,
                ),
                model(
                    asset_server,
                    "forest-trail/models/clover_02.glb#Scene0",
                    Vec2::new(0.85, 1.55),
                    0.002,
                    Vec2::new(-0.014, 0.0),
                    0.035,
                ),
            ],
            path_stones: vec![
                model(
                    asset_server,
                    "forest-trail/models/path_round_01.glb#Scene0",
                    Vec2::new(2.8, 5.4),
                    0.008,
                    Vec2::new(-0.025, -0.006),
                    0.015,
                ),
                model(
                    asset_server,
                    "forest-trail/models/path_square_01.glb#Scene0",
                    Vec2::new(2.6, 5.0),
                    0.013,
                    Vec2::new(-0.025, -0.006),
                    0.015,
                ),
                model(
                    asset_server,
                    "forest-trail/models/pebble_round_01.glb#Scene0",
                    Vec2::new(3.0, 5.0),
                    0.008,
                    Vec2::new(-0.025, -0.006),
                    0.015,
                ),
            ],
        }
    }

    fn profile_for(&self, kind: &str, world: Vec2) -> Option<&ModelProfile> {
        let (profiles, salt) = match kind {
            "tree" => (&self.trees, 10),
            "pine" => (&self.pines, 20),
            "twisted_tree" => (&self.twisted_trees, 30),
            "bush" => (&self.bushes, 40),
            "fern" => (&self.ferns, 50),
            "plant" => (&self.plants, 60),
            "plant_big" => (&self.plant_bigs, 65),
            "rock" => (&self.rocks, 70),
            "flower" => (&self.flowers, 80),
            "mushroom" => (&self.mushrooms, 90),
            "grass" => (&self.grasses, 110),
            "clover" => (&self.clovers, 115),
            "path_stone" => (&self.path_stones, 120),
            _ => return None,
        };
        pick_profile(profiles, hash_vec2(world, salt))
    }

    fn scene_handles(&self) -> Vec<Handle<WorldAsset>> {
        [
            self.trees.as_slice(),
            self.pines.as_slice(),
            self.twisted_trees.as_slice(),
            self.bushes.as_slice(),
            self.ferns.as_slice(),
            self.plants.as_slice(),
            self.plant_bigs.as_slice(),
            self.rocks.as_slice(),
            self.flowers.as_slice(),
            self.mushrooms.as_slice(),
            self.grasses.as_slice(),
            self.clovers.as_slice(),
            self.path_stones.as_slice(),
        ]
        .into_iter()
        .flat_map(|profiles| profiles.iter().map(|profile| profile.scene.clone()))
        .collect()
    }
}

impl Texture for TrailTexture {
    fn sample(&self, channel: TextureChannel, p: ScatterVec2) -> f32 {
        let distance = (p.x - trail_center_x(p.y)).abs();
        let path = 1.0 - smoothstep(PATH_HALF_WIDTH * 0.78, PATH_HALF_WIDTH * 1.35, distance);
        let roadside = smoothstep(PATH_HALF_WIDTH * 1.08, PATH_HALF_WIDTH * 1.55, distance);
        let close_falloff =
            1.0 - smoothstep(PATH_EDGE_WIDTH * 1.75, FOREST_FULL_WIDTH * 1.10, distance);
        let edge = smoothstep(PATH_HALF_WIDTH * 0.92, PATH_HALF_WIDTH * 1.55, distance)
            * (1.0 - smoothstep(PATH_EDGE_WIDTH * 1.35, FOREST_FULL_WIDTH * 0.78, distance));
        let forest = roadside * close_falloff * forest_noise(p);
        let damp = forest * smoothstep(0.46, 0.95, damp_noise(p));

        match channel {
            TextureChannel::R => path.clamp(0.0, 1.0),
            TextureChannel::G => edge.clamp(0.0, 1.0),
            TextureChannel::B => forest.clamp(0.0, 1.0),
            TextureChannel::A => damp.clamp(0.0, 1.0),
        }
    }
}

fn model(
    asset_server: &AssetServer,
    path: &'static str,
    scale: Vec2,
    base_lift: f32,
    height_jitter: Vec2,
    max_tilt: f32,
) -> ModelProfile {
    let path = path.strip_suffix("#Scene0").unwrap_or(path);
    ModelProfile {
        scene: asset_server.load(GltfAssetLabel::Scene(0).from_asset(path)),
        scale,
        base_lift,
        height_jitter,
        max_tilt,
    }
}

fn pick_profile(profiles: &[ModelProfile], seed: u32) -> Option<&ModelProfile> {
    let len = profiles.len();
    if len == 0 {
        return None;
    }
    let idx = (hash01(seed) * len as f32).floor() as usize;
    profiles.get(idx.min(len - 1))
}

fn trail_position(distance: f32) -> Vec3 {
    Vec3::new(trail_center_x(distance), distance, 0.0)
}

fn trail_tangent(y: f32) -> Vec3 {
    let before = Vec2::new(trail_center_x(y - 1.0), y - 1.0);
    let after = Vec2::new(trail_center_x(y + 1.0), y + 1.0);
    (after - before).extend(0.0).normalize_or(Vec3::Y)
}

fn trail_center_x(y: f32) -> f32 {
    (y * 0.006).sin() * 27.0 + (y * 0.017 + 1.8).sin() * 10.5 + (y * 0.0027 + 0.4).sin() * 18.0
}

fn forest_noise(p: ScatterVec2) -> f32 {
    let a = (p.x * 0.031 + p.y * 0.011).sin();
    let b = (p.x * -0.017 + p.y * 0.026 + 2.1).sin();
    (0.88 + 0.12 * a + 0.10 * b).clamp(0.0, 1.0)
}

fn damp_noise(p: ScatterVec2) -> f32 {
    let a = (p.x * 0.046 + p.y * 0.019 + 0.6).sin();
    let b = (p.x * -0.021 + p.y * 0.037 + 3.4).cos();
    (0.5 + 0.32 * a + 0.28 * b).clamp(0.0, 1.0)
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
fn hash_vec2(v: Vec2, salt: u32) -> u32 {
    let mut h = v.x.to_bits() ^ v.y.to_bits() ^ salt;
    h = h.wrapping_mul(0x9E3779B9);
    h ^= h >> 16;
    h = h.wrapping_mul(0x85EBCA6B);
    h ^= h >> 13;
    h = h.wrapping_mul(0xC2B2AE35);
    h ^ (h >> 16)
}

#[inline]
fn hash01(h: u32) -> f32 {
    (h as f32) / (u32::MAX as f32)
}
