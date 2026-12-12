# CI coverage

Cinlum uses standard GitHub-hosted runners and explicit operating-system labels. The complete gate runs on pull requests, pushes to main/nightly, manual runs, and as a reusable dependency of the release workflow.

| Job | Platforms / tools | What it verifies |
| --- | --- | --- |
| Source quality | Ubuntu, pinned Rust, Python | Rustfmt, synchronized versions, dependency credits, packaging/release helper tests, workflow syntax |
| Desktop | Linux x64/ARM64; Windows x64; macOS Apple silicon/Intel | Locked workspace tests, strict Clippy, production build, package resources/licenses, debug-bridge exclusion |
| Desktop media | macOS ARM and Linux x64, mpv/FFmpeg | Generated video/audio/subtitle fixtures, decode/resize, media transitions, resume state, and audio-stop lifetime without personal media |
| iOS simulator | iPhone and iPad on ARM macOS | Native SwiftUI first-launch/provider-form tests with XCTest |
| tvOS simulator | Apple TV on ARM macOS | Native navigation tests with XCTest |
| Apple devices | iOS and tvOS ARM64 | Unsigned device-architecture compilation |
| Android host/build | Linux, JDK 17, SDK 36, NDK 28 | JNI/JVM tests, debug/release lint, both release ABIs, resolved dependency-credit consistency |
| Android emulator | API 26 and API 36, x86_64 | Installed-app UI and native SQLite persistence tests |
| Dependency security | RustSec, GitHub dependency review | Known lockfile vulnerabilities and dependency changes |
| Secret scan | Gitleaks | Accidental credentials in the public Git history |

An aggregate **All supported platforms passed** check fails if a required job fails, is cancelled, or does not run. Simulator/JUnit helpers additionally reject zero-test results. A compile-only job is labeled as such.

## Evidence and isolation

Native Apple tests create a new simulator and remove only that simulator when finished. Result bundles, logs, JUnit reports, and desktop archives use unique job artifact names with seven-day retention.

Tests use temporary databases, generated fixtures, and local mock services. They do not use a maintainer's personal media-server accounts. Four opt-in desktop media tests are explicitly executed by the media job with a null audio sink. The real-server integration diagnostic stays separate; its ignored status is visible rather than represented as coverage.

No hosted runner tests a physical iPhone, hardware HDR behavior, every codec/file combination, or an app store installation. Those require separate device/media validation.

## Toolchain and dependency policy

Rust is pinned in rust-toolchain.toml. Cargo uses Cargo.lock with --locked. Android uses its checked-in wrapper, pinned SDK/NDK settings, and committed Gradle dependency locks. Apple package references use immutable revisions. Action references use full commit SHAs.

Known vulnerable dependencies fail the Rust audit. Unmaintained-package advisories are reported separately because a warning is not the same as a demonstrated vulnerability; changes should be reviewed upstream and tracked without silently suppressing the advisory.

The secret scanner's only initial exception is an exact deterministic SHA-256 cache-key fixture. It does not exclude application source or broad categories of credentials.

## Privileges

Pull-request jobs use contents:read and do not receive release signing secrets. The workflows do not use pull_request_target to execute contributor code. Only the manually dispatched publication job can create tags/releases and request artifact attestations. Android signing secrets are used only by the manual Android release build.

CI does not deploy cinlum.com or publish a release on push. Stable and nightly publication always requires an explicit Release workflow dispatch.
