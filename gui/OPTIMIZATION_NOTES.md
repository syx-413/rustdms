# Optimization Notes

## Completed Changes

### 1. Render safety rollback

- Reverted the risky cached-range change that caused incorrect waveform display after zooming.
- Restored the original `cached_range = (d_min, d_max)` behavior in `src/app/ui_plot.rs`.
- Removed the buffered-range cache writeback logic from `src/app/data_ops.rs`.

Result:
- Zoomed waveform display matches the previous correct behavior again.

### 2. Faster Y auto-scale

- Added a per-channel absolute peak cache: `channel_peak_abs`.
- Populated it once during data load in `src/app/data_ops.rs`.
- Changed `auto_scale_y()` to use the cached peak values instead of rescanning all raw samples.

Files:
- `src/app/mod.rs`
- `src/app/data_ops.rs`

Result:
- Channel switching and auto Y scaling are lighter.
- No intended change to waveform content.

### 3. Panel module split

- Split channel selector UI into `src/app/ui_channel_selector.rs`.
- Split FFT setup/result UI into `src/app/ui_fft.rs`.
- Split help UI into `src/app/ui_help.rs`.
- Split marker editor UI into `src/app/ui_marker_editor.rs`.
- Reduced responsibilities of `src/app/ui_panels.rs` to integration and remaining overlay panels.

Files:
- `src/app/mod.rs`
- `src/app/ui_panels.rs`
- `src/app/ui_channel_selector.rs`
- `src/app/ui_fft.rs`
- `src/app/ui_help.rs`
- `src/app/ui_marker_editor.rs`

Result:
- UI structure is easier to maintain.
- Follow-up changes can be isolated by feature.

### 4. Stable channel iteration order

- Main plot channel collection uses `channel_names` order filtered by `selected_channels`.
- Overview plot drawing also uses stable `channel_names` order.

File:
- `src/app/ui_plot.rs`

Result:
- Plot overlay order and legend ordering are more predictable.

### 5. Overview interaction alignment

- Changed overview click/drag behavior to align navigation to estimated overview bucket width.
- This reduces the mismatch where overview shows a strong extremum but the next zoomed view lands on a nearby zero segment.

File:
- `src/app/ui_plot.rs`

Result:
- Jumping from overview to detailed view is closer to the actual extremum region.

### 6. Safe overview max-value optimization

- Overview amplitude range no longer rescans `overview_data` every frame.
- It now uses the existing `channel_peak_abs` cache.

File:
- `src/app/ui_plot.rs`

Result:
- Lower repeated work during overview rendering.
- No intended change to waveform meaning.

### 7. Continued panel split

- Split help UI into a dedicated module.
- Split marker editor UI into a dedicated module.
- Kept `ui_panels.rs` focused on integration and overlay composition.

Files:
- `src/app/ui_help.rs`
- `src/app/ui_marker_editor.rs`
- `src/app/ui_panels.rs`

Result:
- Remaining panel responsibilities are easier to isolate and modify.

### 8. Loader type cleanup

- Introduced narrower aliases in `src/data_loader.rs`:
  - `WaveformData`
  - `SampleRate`
  - `DataLoaderError`
- Kept behavior unchanged while making loader signatures easier to maintain.

File:
- `src/data_loader.rs`

Result:
- Cleaner internal typing.
- Lower risk of future clippy type-complexity noise in this module.

### 9. Shared main-plot cache storage

- Changed `cached_downsampled_data` from deep-copied `Vec<[f64; 2]>` storage to shared `Arc<[PlotPoint]>`.
- Changed the main plot rendering path to borrow cached point slices instead of cloning full point vectors on cache hits.
- Kept downsampling, LOD selection, and zoom semantics unchanged.

Files:
- `src/app/mod.rs`
- `src/app/data_ops.rs`
- `src/app/ui_plot.rs`

Result:
- Lower allocation and copy cost in the main plot render path.
- Reduced cache-hit overhead without touching waveform correctness logic.

### 10. Shared overview cache storage

- Changed `overview_data` from `Vec<[f64; 2]>` storage to shared `Arc<[PlotPoint]>`.
- Changed overview rendering to borrow cached point slices instead of cloning overview vectors on every frame.
- Kept the overview downsampling algorithm and navigation behavior unchanged.

Files:
- `src/app/mod.rs`
- `src/app/data_ops.rs`
- `src/app/ui_plot.rs`

Result:
- Lower allocation and copy cost in the overview render path.
- Keeps overview rendering behavior the same while reducing per-frame overhead.

## Validation Performed

- Ran `cargo fmt`
- Ran `cargo check`

Current status:
- GUI crate compiles successfully.
- Remaining warnings are from the upstream `rustdms` library, not from the recent GUI refactors.

## Important Notes

- A previous render-cache optimization caused waveform inaccuracies during zoom and was rolled back.
- Any future data-path optimization should avoid changing cache semantics unless verified against real zoom workflows.
codex resume 019d9bf2-8846-7ab0-837a-248f1af56dd3
