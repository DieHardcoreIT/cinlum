# Releasing Cinlum

## Channels and versions

| Channel | Source branch | Tag | GitHub release |
| --- | --- | --- | --- |
| Stable | main | v3.0.0 | Stable; can become Latest |
| Nightly | nightly | v3.0.0-nightly.20261212.101 | Prerelease; never Latest |

VERSION contains the canonical numeric Semantic Versioning value. Keep a version bump in its own reviewed change:

~~~bash
python3 scripts/version.py set 3.1.0
python3 scripts/version.py check
~~~

The helper synchronizes Cargo, Cargo.lock, Android, Apple targets, and the macOS bundle. CI rejects drift.

Release runs stamp a disposable checkout. A nightly stamp adds its UTC date and unique run/build number to the Cargo and Android display versions. Apple marketing versions remain numeric; the build number differentiates builds. Neither the release workflow nor a version stamp pushes changes back to a branch.

The build number is the workflow run number multiplied by 100 plus its attempt. Attempts 100 and above are refused. This keeps Android upgrade codes increasing across normal stable and nightly runs.

Publication is serialized across both channels and refuses a build number at or below one already published. If an old run finishes after a newer release, start a fresh run. Do not manually publish an older draft after a newer build; Android can reject that downgrade.

## Start a release

The workflow must first exist on the default branch. The nightly branch must contain the reviewed source you intend to ship; promote changes through a pull request rather than resetting it.

1. Open **Actions → Release → Run workflow**.
2. Select **main** for stable or **nightly** for nightly.
3. Select the matching channel.
4. Leave **Publish** off for a draft, or enable it to publish after every check succeeds.

Equivalent commands:

~~~bash
gh workflow run release.yml --repo Dwayne1337/cinlum --ref main -f channel=stable -F publish=false
gh workflow run release.yml --repo Dwayne1337/cinlum --ref nightly -f channel=nightly -F publish=false
~~~

The workflow refuses a channel/branch mismatch and an existing release tag. The exact dispatch commit is frozen before builds begin. No job substitutes a later branch head.

Merge changes under .github/workflows/ into main before releasing them from nightly, then bring the reviewed workflow changes into nightly. GitHub's built-in workflow token cannot create or update a release whose target introduces workflow-file changes relative to the default branch. The release intentionally uses that limited token; see [GitHub's release API permissions](https://docs.github.com/en/rest/releases/releases#create-a-release).

## What must pass

The release workflow calls the same complete CI workflow as a pull request, including all desktop platforms, native Apple simulator tests, unsigned Apple device builds, Android unit/lint/emulator tests, dependency review where applicable, and Rust vulnerability checks.

Only after the gate succeeds does it build release artifacts from the frozen source. The final job requires all seven outputs:

- macOS Apple silicon and Intel app archives.
- Windows x64 portable archive.
- Linux x64 and ARM64 archives.
- Signed Android APK containing both supported ABIs.
- Matching source archive with exact vendored Rust dependencies, Android runtime source archives and native build provenance, license notices, and rebuild instructions.

The source archive starts from Git-tracked files at the frozen commit. It never packages a developer's working folder, private Git history, local signing directory, database, or build cache. Its deliberate version-stamp changes match those used to build the binaries.

Source packaging validates the copied Rust dependency notices with an empty Cargo cache in offline mode. It also collects the Android runtime sources described by licenses/android-source.json, verifies their exact hashes and sizes, and fails if a required source is missing or changed. The android-source/ directory contains Java/Kotlin source archives plus native source and build provenance for the libraries present in the APK.

The publication job creates release-manifest.json and SHA256SUMS, verifies them, generates GitHub build attestations, creates an immutable tag, and uploads a draft. Release notes combine the exact source/build identity and installation limits with GitHub's generated change list, using the categories in .github/release.yml. The job verifies the complete uploaded asset set and sizes before optionally making the release public. Nightlies are always prereleases and never change Latest.

## Signing and distribution scope

Android release signing uses four repository secrets:

| Secret | Purpose |
| --- | --- |
| ANDROID_KEYSTORE_BASE64 | Base64-encoded release keystore |
| ANDROID_KEYSTORE_PASSWORD | Keystore password |
| ANDROID_KEY_ALIAS | Signing-key alias |
| ANDROID_KEY_PASSWORD | Signing-key password |

Use one persistent release key for both channels. Losing it prevents ordinary upgrades to previously installed APKs. Keep its recovery copy outside Git in a secure place. The workflow decodes the key only into the runner's temporary directory, never prints it, and deletes that temporary file even when the build fails. A missing key or an unsigned APK fails the release.

Pull-request CI has no signing credentials and can build an unsigned Android release for compilation checks. Android signatures are verified before release packaging.

macOS archives currently use an ad-hoc signature, without Developer ID notarization. Windows builds currently have no Authenticode certificate. The release notes and installation guide state this explicitly. Do not describe those builds as notarized or store-signed.

Desktop archives use a separately installed libmpv runtime; they do not bundle arbitrary FFmpeg/mpv binaries. A future bundled-runtime release must include that exact runtime's notices and corresponding source.

**iOS/iPadOS/tvOS are source-build platforms in this release system.** CI compiles and tests them. Public Apple mobile binaries are deliberately excluded until all MPVKit static-framework source and relink inputs have been verified and packaged, and an intended distribution signing route has been configured.

## Failed and interrupted runs

A failure before publication creates no public release. A failure during upload leaves a draft for inspection. Tags and assets are never force-updated or overwritten automatically.

If a draft exists, inspect its exact commit and assets before deciding how to recover. Do not rerun with a moved tag. A published stable tag must never be reused; fix the issue in a new patch version. A fresh nightly run creates a new unique prerelease.

Delete an abandoned draft/tag only as a deliberate maintainer decision after verifying that it was never published or used; the workflow will not do this for you.

## Repository configuration

Use main as the default branch. Protect main and nightly from force pushes and deletion, require pull requests and the **All supported platforms passed** check, and restrict release workflow modification to reviewed changes. Enable private vulnerability reporting and secret scanning/push protection where available.

GitHub Actions needs permission to create releases only in the final publication job; workflow defaults remain read-only. Actions are pinned to immutable commits and updated through Dependabot.

Standard GitHub-hosted compute is free for public repositories. Larger runners, concurrency, storage, and job-duration limits still apply. CI uses standard runners, cancellation of superseded PR runs, and seven-day diagnostic/artifact retention. Release assets provide the durable downloads.

## Maintainer verification

For a first release or a workflow change, start with a nightly draft. Download its artifacts, verify SHA256SUMS and attestations, test the native desktop archive and signed APK, and inspect the source archive's rebuild instructions. Publish a stable version after the exact required checks pass and any platform-specific limitations are reflected in the release notes.
