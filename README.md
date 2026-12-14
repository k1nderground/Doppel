# Doppel

**Local desktop photo editing for Apple Silicon macOS.** Select faces from a source photo, assign them to one or more faces in an original, and preview or export a full-resolution result. No account, upload service or cloud inference is required.

[**Download for macOS**](https://github.com/k1nderground/Doppel/releases/latest) · [Русский язык](docs/USAGE.ru.md) · [MIT License](LICENSE) · [Model provenance and licenses](docs/models.md)

## Install on macOS

**Requirements:** a Mac with Apple Silicon (M1 or newer), macOS 13 or later, free disk space for the local runtime and selected model weights, and internet access during first-time setup. This installer is not intended for Intel Macs, Windows, or Linux.

1. Download **Doppel-1.0.0-macos-arm64.dmg** from the [latest GitHub release](https://github.com/k1nderground/Doppel/releases/latest).
2. Open the disk image and drag **Doppel.app** into **Applications**. Eject the disk image.
3. Launch Doppel from Applications. This build is ad-hoc signed, not notarized by Apple; macOS may block it under its normal security policy. Do not disable system security protections.
4. Wait for the isolated Python engine to finish its first-time setup. Open **Models** in the right-hand panel, install and select GHOST (recommended), or choose SimSwap. GFPGAN is optional. Once the dependencies and weights are installed, photo processing works offline.

For integrity verification, compare the SHA-256 of the downloaded DMG with the release file `SHA256SUMS`.

Model weights are downloaded separately from their verified distribution sources and are not included in the DMG. Some model weights are limited to noncommercial research; see [model provenance and licenses](docs/models.md).

## Workflow

1. Open a photo in **Original**; open a source photo in **Stock Image**. Use the file picker, drop a supported image or use the Explorer. The camera is optional and requires permission.
2. Select a face in Stock and one or more target faces in Original. Create additional assignment groups to use different source faces. A manual selection is available for missed detections.
3. Choose **Preview** for a quick reduced-resolution result, or **Process** for the original resolution. The optional restoration effect trades speed for detail.
4. Inspect the result using original-only, result-only, side-by-side or split comparison, with a full-screen display option. History supports undo and redo within the current session.
5. Press **Save** for the current full result and choose a new PNG/JPEG/WebP path. Originals are not overwritten. Temporary images and session history are cleared when the application closes.

The interface supports Russian and English, light and dark themes, adjustable panels, local folder browsing, and separate Settings/History windows. A signed updater verifies downloads and requests confirmation before installation. Signed updates are distributed through GitHub Releases.

## Verified performance

Apple M3, 8 GB RAM, macOS: GHOST on CoreML, one source and one target face, already analyzed, 1920 × 1080, restoration disabled, 20 measured UI runs after 3 warm-ups.

| Mode | Median | p95 |
| --- | ---: | ---: |
| Full resolution | 0.19 s | 0.33 s |
| Preview | 0.14 s | 0.16 s |

These are measured local results, not a guarantee for every photo, model or computer. Cold start, detection, multi-face photos, 4K and restoration can take longer. The core suite exercises real multi-face 4K processing, unassigned-face preservation, cancellation and memory guards.

## Development

To build the application from source on Apple Silicon, install Node.js 24 LTS, the macOS command-line developer tools, and stable Rust (1.94 or newer):

```sh
npm ci
bash scripts/build-mac.sh
open src-tauri/target/release/bundle/macos/Doppel.app
# Optional distribution disk image:
bash scripts/make-dmg.sh
```

Run the checks:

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

The Python and browser integration suites require locally installed model weights and the synthetic fixtures listed in the [model provenance](docs/models.md) document. A local development environment may set `DOPPEL_MODELS_DIR` to an existing verified model directory. The macOS package is built locally with ad-hoc signing; distribution notarization and Windows/Linux support have not been verified.

## License

Doppel's original source code and documentation are available under the [MIT License](LICENSE). See [third-party notices](THIRD_PARTY_NOTICES.txt) for component attributions. Third-party software and separately downloaded model weights retain their own licenses and terms; MIT does not grant rights to those weights.

**Privacy and consent:** use only images you own or have permission to edit. Do not impersonate others or publish misleading edits. Source photos and edited results stay on your device. Model/runtime downloads and optional update checks contact their configured distribution servers.
