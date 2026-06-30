# bevy_map_scatter_examples

These examples target `bevy_map_scatter` 0.5 and Bevy 0.19. Run any example with `cargo run -p bevy_map_scatter_examples --bin <name>` (add `--release` for faster renders).

## Streaming

### Spaceflight Streaming
Source: [src/bin/streaming-spaceflight.rs](src/bin/streaming-spaceflight.rs)

Run with:

```bash
cargo run -p bevy_map_scatter_examples --bin streaming-spaceflight --release
```

Stream chunks around a moving ship and spawn/despawn 3D stars, asteroids, debris, and comets as you fly forward. The HUD uses Bevy 0.19 text internals explicitly via `FontSize::Px`, and the emissive material strengths were kept tuned for Bevy 0.19's linear-space bloom luma calculation.

### Forest Trail Streaming
Source: [src/bin/streaming-forest-trail.rs](src/bin/streaming-forest-trail.rs)

Run with:

```bash
cargo run -p bevy_map_scatter_examples --bin streaming-forest-trail --release
```

Streams terrain chunks ahead of an automatic low trailing camera on a winding forest path. The scene uses a curated offline subset of Poly Pizza's CC0 Quaternius Stylized Nature MegaKit for trees, bushes, grasses, flowers, mushrooms, rocks, and path stones.

### Minimal Streaming
Source: [src/bin/streaming-minimal.rs](src/bin/streaming-minimal.rs)

Run with:

```bash
cargo run -p bevy_map_scatter_examples --bin streaming-minimal
```

Stream chunks around a drifting anchor and attach simple emissive cubes to placements. This example also demonstrates Bevy 0.19 observer run conditions by gating placement logging with an example-only `PlacementLogging` resource.

## Asset and event basics

### Quick Start
Source: [src/bin/quick-start.rs](src/bin/quick-start.rs)

Run with:

```bash
cargo run -p bevy_map_scatter_examples --bin quick-start
```

Loads a `.scatter` asset, triggers one scatter request, and logs the finished result.

### Events Minimal
Source: [src/bin/events-minimal.rs](src/bin/events-minimal.rs)

Run with:

```bash
cargo run -p bevy_map_scatter_examples --bin events-minimal
```

Shows how to subscribe to forwarded scatter messages while also observing the final scatter result.

## 3D

### 3D Text Effect
Source: [src/bin/3d-text-effect.rs](src/bin/3d-text-effect.rs)

Run with:

```bash
cargo run -p bevy_map_scatter_examples --bin 3d-text-effect
```

Shows a 2D mask-driven scatter rendered as animated 3D cubes.

![3D Text Effect](images/3d-text-effect.png)

## Checks

Check all Bevy example binaries with:

```bash
cargo check -p bevy_map_scatter_examples --bins
```
