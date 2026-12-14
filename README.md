# Doppel

An in-development desktop photo editor for macOS (Apple Silicon first). The project focuses on local, offline, consent-based image editing; no accounts or photo uploads.

The local neural engine has been measured on Apple M3. GHOST 1 and SimSwap 256 are supported experimental bundles; GHOST on CoreML is the preferred configuration on the tested machine. Optional GFPGAN restoration is slower and disabled by default. See [model provenance](docs/models.md) and [the verified manifest](manifests/models.json). Model weights and private inputs are not included in this repository. The application is not yet a release candidate.

Use only images you own or have permission to edit. Model licenses are separate from the application source.
