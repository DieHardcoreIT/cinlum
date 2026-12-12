# License inventory maintenance

This directory preserves third-party license/copyright notices and records where
they came from. It does not relicense dependencies under Cinlum's GPL license.

## Refreshing a dependency change

1. Update the dependency and its lockfile deliberately.
2. Run `python3 scripts/android-credits.py --write --write-locks` when Android
   dependencies change. This resolves release, unit-test, and instrumented-test
   classpaths and copies their embedded notices and POM attribution metadata.
3. Run `python3 scripts/credits.py --write` to update the Rust inventory and the
   combined credits document. Missing root license files must be recovered from
   the package's immutable upstream source and recorded in `upstream-sources.json`.
4. Run both commands with `--check`. CI performs these checks independently.

An Android runtime change also requires reviewing `android-source.json`: keep
the exact Maven source JAR hashes and any native source/build revisions current.
Run `python3 scripts/android-source.py --check` for coverage. Release source
packaging calls `--bundle DESTINATION` to fetch and verify the actual sources;
APK packaging calls `--verify-apk FILE` to reject unaccounted native libraries.
The source bundle and rebuild process are described in `android-source-README.md`.

`rust/` and `android/` are generated from the exact resolved package archives.
Rust archive checksums come from `Cargo.lock`, so a registry-cache checkout and
the corresponding vendored source archive produce the same inventory. Archived
Android POMs retain their original bytes with a `.xml.txt` suffix: they document
upstream attribution and are not independently buildable Maven projects. The
actual resolved Android dependency graph remains locked in Gradle and reviewed
by CI, including dependency-security checks.
Do not edit copied license texts. `upstream/` and `android-upstream/` preserve
omitted upstream material with source URLs and SHA-256 hashes. A standard license
reference is explicitly marked as such when an older upstream distribution has
only a manifest license declaration; it is not presented as an upstream-authored
copyright notice.

`assets/` contains the original bundled font and shader notices; their source
hashes are recorded in `asset-sources.json`. `origins/` preserves the old Plezy
brand notice as historical provenance. `rust-std/` contains the attribution
inventory shipped by the pinned Rust toolchain, independently of Cargo crates.

`apple/dependencies.json` records MPVKit's selected iOS framework archives,
checksums, and immutable build repositories. Updating MPVKit or FFmpeg requires
refreshing that provenance and reviewing the actual source inputs. Public Apple
binary releases remain disabled until all corresponding-source/relink inputs
have been verified; desktop and Android release packaging is separate.

To assemble a distribution's notice directory, run:

```bash
python3 scripts/credits.py --bundle /path/to/staging/licenses
```

Keep the resulting nested directory structure intact. Root `CREDITS.md` is
generated from `credits-header.md` and the locked inventories; edit the header,
then regenerate, instead of changing the generated table by hand.
