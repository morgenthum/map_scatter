# Bevy Integration

`bevy_map_scatter` wraps the core crate with asset loading, async execution, and ECS-friendly results.

## Install

```toml
[dependencies]
bevy = "0.19"
bevy_map_scatter = "0.5"
```

The plugin enables `serde` and `ron` by default so you can author `*.scatter` assets.

## Add the plugin

```rust
use bevy::prelude::*;
use bevy_map_scatter::prelude::*;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .add_plugins(MapScatterPlugin)
        .run();
}
```

## Author a scatter plan (RON)

Plans are assets. Create a file like `assets/simple.scatter`:

```ron
(
  layers: [
    (
      id: "trees",
      kinds: [
        (
          id: "tree",
          spec: (
            nodes: {
              "probability": Constant(
                params: ConstantParams(value: 1.0),
              ),
            },
            semantics: {
              "probability": Probability,
            },
          ),
        ),
      ],
      sampling: PoissonDisk(
        radius: 2.5,
      ),
      selection_strategy: WeightedRandom,
    ),
  ],
)
```

## Trigger a run

Load the plan and send a `ScatterRequest` once it is ready:

```rust
use bevy::prelude::*;
use bevy_map_scatter::prelude::*;

#[derive(Resource, Default)]
struct PlanHandle(Handle<ScatterPlanAsset>);

fn load_plan(mut handle: ResMut<PlanHandle>, assets: Res<AssetServer>) {
    handle.0 = assets.load("simple.scatter");
}

fn trigger_request(
    mut commands: Commands,
    mut once: Local<bool>,
    handle: Res<PlanHandle>,
    assets: Res<Assets<ScatterPlanAsset>>,
) {
    if *once || assets.get(&handle.0).is_none() {
        return;
    }

    let domain = Vec2::new(100.0, 100.0);
    let config = RunConfig::new(domain)
        .with_chunk_extent(32.0)
        .with_raster_cell_size(1.0);

    let entity = commands.spawn_empty().id();
    commands.trigger(ScatterRequest::new(entity, handle.0.clone(), config, 123));

    *once = true;
}

fn on_finished(finished: On<ScatterFinished>) {
    info!("Placed {} instances", finished.result.placements.len());
}
```

## Register textures

To use Bevy `Image` assets inside field graphs, snapshot them to `ImageTexture` and register them in the shared registry. The registry is an `Arc<TextureRegistry>`, so use `Arc::make_mut` to register.

```rust
use std::sync::Arc;
use bevy::prelude::*;
use bevy_map_scatter::prelude::*;

#[derive(Resource)]
struct HeightmapHandle(Handle<Image>);

fn register_textures(
    mut registry: ResMut<ScatterTextureRegistry>,
    images: Res<Assets<Image>>,
    handle: Res<HeightmapHandle>,
) {
    let Some(image) = images.get(&handle.0) else {
        return;
    };

    let Some(texture) = ImageTexture::from_image(image, Vec2::new(100.0, 100.0)) else {
        return;
    };

    Arc::make_mut(&mut registry.0).register("heightmap", texture);
}
```

If the source image changes, create a new `ImageTexture` snapshot and re-register it.

Use `ImageTexture::try_from_image` when tooling needs to distinguish unsupported formats, missing CPU pixel data, invalid dimensions, invalid domain extents, or unexpected buffer lengths. `ImageTexture::from_image` remains a compact `Option` wrapper for simple cases.

## Saving edited plans

Editor and tooling workflows can save modified `ScatterPlanAsset` values back to `.scatter` RON with `ScatterPlanAssetSaver` and Bevy's `save_using_saver` API. This saver is available when the default `ron` feature is enabled.

## Streaming (optional)

For large or moving worlds, enable chunked streaming around an anchor entity:

- Add `MapScatterStreamingPlugin`.
- Attach `ScatterStreamSettings` to an entity that moves through the world.
- Listen for `ScatterStreamPlacement` components on spawned entities.

## Tips

- Use deterministic seeds during development to compare changes.
- Keep domain sizes consistent with texture mappings.
- Use overlay masks to prevent overlap between layers.
- Inspect `ScatterMessage` events for diagnostics.
- Request entities own in-flight scatter jobs. Despawning the request entity cancels unfinished work and cancelled jobs do not emit `ScatterFinished`.

## Migration from Bevy 0.18

For `bevy_map_scatter` 0.5, use Bevy 0.19 and keep `map_scatter` on 0.4. Requests and completions use Bevy 0.19 `EntityEvent` observers (`Commands::trigger`, `On<ScatterFinished>`), diagnostics use messages (`MessageReader<ScatterMessage>`), reflected scatter asset types include `Handle<ScatterPlanAsset>`, and Bevy 0.19 BSN should be treated as code-driven upstream functionality rather than `.bsn` asset loading provided by this crate.

## Local checks

```bash
cargo fmt --all -- --check
cargo check --workspace --all-targets
cargo test --workspace
cargo check -p bevy_map_scatter --no-default-features
cargo check -p bevy_map_scatter --all-features
cargo check -p bevy_map_scatter_examples --bins
```

## Examples

- `cargo run -p bevy_map_scatter_examples --bin quick-start`
- `cargo run -p bevy_map_scatter_examples --bin streaming-minimal`
