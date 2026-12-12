# Security policy

## Reporting a vulnerability

Use [GitHub private vulnerability reporting](https://github.com/Dwayne1337/cinlum/security/advisories/new) when it is available. If that entry point is not enabled, open an issue asking for a private reporting channel without including exploit details, credentials, personal server URLs, or user data.

Include the affected Cinlum version, platform, impact, and the minimum information needed to understand the issue. Do not test against another person's server or account.

## Supported versions

Security fixes target the latest stable version on main. Nightly builds are development snapshots and can contain regressions. Use the latest stable release for ordinary use.

## Trust boundaries

Cinlum connects to user-configured media servers and handles their access tokens and media responses. Prefer HTTPS outside a trusted local network. The optional developer debug bridge is excluded from production packages.

Pull-request CI uses read-only repository tokens and no release secrets. Release signing credentials are restricted to manually dispatched release jobs. All released assets identify their source commit and include SHA-256 checksums. Third-party runtime components, including a separately installed desktop libmpv, must be updated by their own package manager or distribution process.

## Dependency checks

Required CI checks Cargo's lockfile against RustSec and every resolved Android Maven version against OSV. The Android audit includes release and test dependencies and sends only public package coordinates and exact versions. A separate Gradle check verifies that the committed inventory matches the actual locked dependency graph. A vulnerability finding, inventory mismatch, or incomplete advisory query blocks the gate. Scheduled weekly scans check for newly published advisories.

These checks use the advisories known to their databases at the time of the run. Unmaintained Rust dependencies are reported as warnings for upstream review. See [CI coverage](docs/CI.md) for the complete build and test matrix.
