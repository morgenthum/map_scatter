# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.5.0] - 2026-06-30

### Added

- Bevy 0.19 support.
- Reflection registrations for scatter assets, Bevy-facing plan definitions, streaming components, and `Handle<ScatterPlanAsset>`.
- `ScatterPlanAssetSaver` for writing edited `.scatter` RON assets in editor and tooling workflows.
- `ImageTexture::try_from_image` and `ImageTextureError` for explicit CPU image snapshot failures.
- Forest Trail streaming example with curated CC0 nature assets.

### Changed

- In-flight scatter tasks are owned by their request entities and are cancelled when those entities are despawned.

## [0.4.1] - 2025-01-17

- Backfilled the missing 0.4.0 changelog entry.
- Logo changed.
- Fixed README.md compatibility

## [0.4.0] - 2025-01-17

- Bevy 0.18 support.
- Streaming support.

## [0.3.0] - 2025-10-21

### Changed

- Make `serde` and `ron` optional dependencies behind features "serde" and "ron".
- Default features include both `serde` and `ron` to keep `.scatter` asset loading working out of the box.

## [0.2.0] - 2025-10-06

### Added

- Initial release of `bevy_map_scatter` core crate.
