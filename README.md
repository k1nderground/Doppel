# Doppel

**Local desktop photo editing for Apple Silicon macOS.** Select faces from a source photo, assign them to one or more faces in an original, and preview or export a full-resolution result. No account, upload service or cloud inference is required.

[Русский язык](docs/USAGE.ru.md) · [Model provenance and licenses](docs/models.md)

## Run Doppel

Build from source using Node.js 24 LTS, the macOS command-line developer tools, and stable Rust (1.94 or newer):

```sh
npm ci
bash scripts/build-mac.sh
open src-tauri/target/release/bundle/macos/Doppel.app
```

Open **Settings → Models** and install a model bundle. The first launch prepares an isolated Python environment and requires internet access for verified dependencies and model downloads. After installation, processing runs offline. GHOST is the recommended model on Apple Silicon; SimSwap is an alternative, and GFPGAN is optional. Weights are not distributed in this repository. The models' licenses impose restrictions; use this project only in accordance with their terms.

## Workflow

1. Open a photo in **Original**; open a source photo in **Stock Image**. Use the file picker, drop a supported image or use the Explorer. The camera is optional and requires permission.
2. Select a face in Stock and one or more target faces in Original. Create additional assignment groups to use different source faces. A manual selection is available for missed detections.
3. Choose **Preview** for a quick reduced-resolution result, or **Process** for the original resolution. The optional restoration effect trades speed for detail.
4. Inspect the result using original-only, result-only, side-by-side or split comparison, with a full-screen display option. History supports undo and redo within the current session.
5. Press **Save** for the current full result and choose a new PNG/JPEG/WebP path. Originals are not overwritten. Temporary images and session history are cleared when the application closes.

The interface supports Russian and English, light and dark themes, adjustable panels, local folder browsing, and separate Settings/History windows. A signed updater verifies downloads and requests confirmation before installation. It will report an unavailable update until signed releases are published.

## Verified performance

Apple M3, 8 GB RAM, macOS: GHOST on CoreML, one source and one target face, already analyzed, 1920 × 1080, restoration disabled, 20 measured UI runs after 3 warm-ups.

| Mode | Median | p95 |
| --- | ---: | ---: |
| Full resolution | 0.19 s | 0.33 s |
| Preview | 0.14 s | 0.16 s |

These are measured local results, not a guarantee for every photo, model or computer. Cold start, detection, multi-face photos, 4K and restoration can take longer. The core suite exercises real multi-face 4K processing, unassigned-face preservation, cancellation and memory guards.

## Development

```sh
npm run lint
npm run typecheck
npm test
npm run build
cargo test --manifest-path src-tauri/Cargo.toml
# With the isolated Python environment and licensed test weights:
python -m pytest -q
npm run test:e2e
bash scripts/dev-mac.sh
```

The Python and browser integration suites require locally installed model weights and the synthetic fixtures listed in the [model provenance](docs/models.md) document. A local development environment may set `DOPPEL_MODELS_DIR` to an existing verified model directory. The macOS package is built locally with ad-hoc signing; distribution notarization and Windows/Linux support have not been verified. No hosted updater release is included.

**Privacy and consent:** use only images you own or have permission to edit. Do not impersonate others or publish misleading edits. Source photos and edited results stay on your device. Model/runtime downloads and optional update checks contact their configured distribution servers.
