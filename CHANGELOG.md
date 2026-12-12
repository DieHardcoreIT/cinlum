# Changelog

Significant user-facing changes are recorded here. Releases follow Semantic Versioning and are tied to immutable Git tags.

## 3.0.0 — Unreleased

### Added

- Cinlum identity, icons, application identifiers, and cinlum.com project links.
- A public native client for Plex, Jellyfin, and Emby across desktop, Apple, and Android.
- Comprehensive cross-platform GitHub Actions checks, including native iPhone/iPad/Apple TV simulator tests and Android emulator tests.
- Manual stable and nightly release channels with synchronized versions, checksums, source bundles, and dependency credits.

### Changed

- Public app branding and network client identification use Cinlum.
- Existing accessible desktop data and saved profile PINs remain compatible.
- Upstream service registrations are not reused; optional Discord presence requires a Cinlum-specific application ID.

### Distribution notes

- Desktop playback uses a separately installed libmpv runtime.
- Apple mobile/TV builds are available from source; CI compiles and tests them, but the public release workflow does not distribute their media-framework binaries.
