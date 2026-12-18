# Publishing to the package registries

Nothing is published yet. This is what to check, registry by registry, before the first release and before each one after it. The first section applies to all of them.

## Before any of them

- One version everywhere. The version is in four places, and they should agree:
  - `version` under `[workspace.package]` in `Cargo.toml` (the library and the CLI)
  - the same in `bindings/Cargo.toml` (the Python module and the UniFFI library; maturin takes the Python version from there)
  - `version` in `bindings/js/package.json`
  - the git tag, which is the bare version, `0.1.0` and not `v0.1.0`, since Swift Package Manager expects that
- The version is permanent. None of these registries lets a version be published twice, even after it is withdrawn. A mistake costs a version number. Use the trial run each section names first.
- The library can be published. `publish = false` in both workspaces keeps every crate off crates.io for now, on purpose. The README says the project is experimental and not for crates.io. Change both when the time comes.
- The descriptions are current. Every manifest lists the notations: `Cargo.toml` of the library, `pyproject.toml`, and `package.json`. Check that they name all seven, UnicodeMath included.
- The licence goes with each package. It is MIT, in `LICENSE` at the root. The `license` field only names it, and does not put the file in a package. Cargo copies in the README, which is outside the crate's folder, but not the licence, so `crates/mathbridge/LICENSE` is a copy, and CI checks that the two agree. If the CLI is published, it needs a copy too. npm needs one in `bindings/js`, or the package goes out without one. Check that maturin's wheel and sdist have it.
- No material that is not ours. The examples from BANA's and ICEB's books (`tests/support/code_book.rs`, `tests/support/ueb_book.rs`, the spec tests that use them, and `examples/corpus.rs`) are not covered by the MIT licence, and the library's `exclude` keeps them out of its package. CI's "The package" step checks the list. Nothing else may ship them either.
- BANA and ICEB have answered. Both decide about the examples from their books at meetings in January 2027. The repository is public, so a release is no time to find that they object; if either does, take its examples out first.
- CI passes on the tag, on all three systems, with every job, including Swift and Kotlin.
- Two-factor authentication on every account below. Publish from GitHub Actions with "trusted publishing" where the registry has it, so that no token sits in the repository's secrets. crates.io, npm, and PyPI have it.
- Names. Check them shortly before the first release, since anyone can take a free one first:
  - crates.io: `mathbridge`
  - npm: `mathbridge`, which was free in December 2026, or a scope such as `@accessware/mathbridge`, which no one else can take
  - PyPI: `mathbridge`
  - Maven Central: `org.accessware:mathbridge`
  - Swift Package Manager has no registry and no names to claim

## crates.io (Rust)

What goes up: the library, `mathbridge`. Perhaps the CLI, `mathbridge-cli`. The binding crates stay unpublished, since they are only the means to the other packages.

1. Set `publish = true` (or remove the field) for the library.
2. Add `rust-version` to the workspace. Edition 2024 needs Rust 1.85 at least, so the real minimum is whatever CI's oldest build proves.
3. `cargo package --list -p mathbridge`: check that `README.md` and `LICENSE` are in the list, and that nothing large or private is, and none of the code books. CI does this on every push. The README sits outside the crate's folder, and Cargo copies it in; this checks that it did. The packaged crate's own tests leave out the code-book tests, which need the files left out.
4. `cargo publish --dry-run -p mathbridge` builds the package exactly as crates.io will. The limit is 10 MB.
5. `cargo doc --no-deps` with no warnings: docs.rs builds the same thing, with the default features, which are all seven notations.
6. Keywords are at most five, and the categories have to be slugs from crates.io's list. Both are fine now.
7. Publish: `cargo publish -p mathbridge`, or from CI with crates.io's trusted publishing.

A version can be yanked later, which stops new projects from picking it, but it cannot be deleted.

## npm (JavaScript)

What goes up: `bindings/js`, built. The package is the one file `dist/mathbridge.js` and its types, `dist/mathbridge.d.ts`.

1. Build it with all seven notations: `node build.mjs` in `bindings/js`. That needs the wasm-bindgen CLI at the version in `Cargo.toml`.
2. `npm test` passes.
3. `npm pack --dry-run` lists what goes up. It should be `dist/`, `README.md`, `LICENSE`, and `package.json`, and nothing else.
4. Check `package.json`: `name`, `version`, `license`, `repository`, `exports`, `types`, and `engines` (Node 22 or later, for top-level await and `DecompressionStream`).
5. Read `bindings/js/README.md` as it will appear on npmjs.com. Links to other files in the repository must be full URLs, since the page is not on GitHub.
6. Publish from CI with provenance: `npm publish --provenance --access public`. The workflow needs `id-token: write`. Provenance lets anyone see that the package was built from this repository.
7. Afterwards, import it in a clean folder, `npm install mathbridge`, and run one translation in Node and in a browser.

npm allows an unpublish only within 72 hours, and never reuses the version.

## PyPI (Python)

What goes up: wheels of `bindings/python` for each platform, and a source distribution.

1. The module is built with pyo3's `abi3-py39`, so one wheel per platform serves every Python from 3.9. Build wheels for:
   - Windows x64, and Windows arm64 if NVDA users on Arm matter
   - macOS arm64 and x86_64 (or one universal2 wheel)
   - Linux x86_64 and aarch64, manylinux. Add musllinux for Alpine.
2. Build them in CI with `PyO3/maturin-action`, and the source distribution with `maturin sdist`.
3. Install each wheel into a fresh virtual environment and run `tests/test_mathbridge.py` against it, not against the source tree.
4. Check the metadata: `twine check dist/*` says whether the README will render on PyPI. Check the classifiers and the `license` field, and add `[project.urls]` entries for documentation and issues if wanted.
5. maturin should put `mathbridge.pyi` in each wheel, with a `py.typed` marker, so that editors see the types. Check with `unzip -l` on a wheel.
6. Upload to TestPyPI first, and install from there: `pip install -i https://test.pypi.org/simple/ mathbridge`.
7. Publish from CI with `pypa/gh-action-pypi-publish` and a trusted publisher set up on PyPI for this repository and workflow.

A file name can never be uploaded twice on PyPI, even after deletion. A broken wheel needs a new version, or a build number.

## Maven Central (Kotlin, for the JVM and Android)

What goes up: the Kotlin that UniFFI writes, and the native library it loads. This needs the most setup.

1. An account on the Central Portal, `central.sonatype.com`.
2. The namespace `org.accessware`, proven by a DNS TXT record on `accessware.org`. That record goes in at Porkbun, where the domain's DNS is.
3. A GPG key for signing, published to a public key server. Every file uploaded is signed with it.
4. Each artifact needs a POM with `name`, `description`, `url`, `licenses`, `developers`, and `scm`, and a sources jar and a javadoc jar besides the main one. Gradle's `maven-publish` and `signing` plugins, or the vanniktech maven-publish plugin, produce all of them.
5. Decide the packaging:
   - JVM: one jar with the native library for each system inside, where JNA looks for it: `win32-x86-64/`, `darwin-aarch64/`, `darwin-x86-64/`, and `linux-x86-64/`. CI builds each on its own runner and puts them together.
   - Android: an AAR with `jniLibs` for `arm64-v8a`, `armeabi-v7a`, and `x86_64`, built with `cargo-ndk`. It has to be a separate artifact, for example `mathbridge-android`.
6. Test the jar from a fresh Gradle project on each system, and the AAR in an emulator, before the release.
7. The portal validates the upload before it is published. Read what it reports.

Nothing on Maven Central can be removed or changed once published.

## Swift Package Manager (Swift, for Apple platforms)

There is no registry. A Swift package is a git repository with a `Package.swift` at its root, and a version is a git tag. What needs doing is making the repository work as one.

1. Build the UniFFI library for every target as a static library:
   - iOS devices, `aarch64-apple-ios`
   - iOS Simulator, `aarch64-apple-ios-sim` and `x86_64-apple-ios`, joined with `lipo`
   - macOS, `aarch64-apple-darwin` and `x86_64-apple-darwin`, joined with `lipo`
2. Put them together into one XCFramework with `xcodebuild -create-xcframework`, with the header and module map that UniFFI writes.
3. Zip it, attach the zip to the GitHub release, and work out its checksum with `swift package compute-checksum`.
4. Write a `Package.swift` with a `binaryTarget` pointing to that URL and checksum, and a Swift target holding the Swift that UniFFI writes. It goes at the repository's root, or in a small repository of its own, since Swift users would otherwise clone the whole project.
5. Tag the version without a `v` (`0.1.0`), which is what Swift Package Manager expects.
6. Test in a fresh Xcode project: add the package by URL, and build for a device, the Simulator, and macOS.
7. Optional: submit the package to the Swift Package Index, which lists it and builds its documentation.

A tag can be moved, but anyone who has already resolved the old one keeps it, and a different checksum breaks their build. Treat tags as permanent.

## After each release

- Install each package as a stranger would, from the registry and not the repository, and translate one expression.
- Update the README's install instructions to match what was published.
- Note what changed in the GitHub release.
