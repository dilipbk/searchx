# Releasing Ferrolight

Releases are built and published by GitHub Actions (`.github/workflows/release.yml`) from a tag. Nothing is built or uploaded by hand, and no version number is edited by hand: the version comes from the tag.

## Versions

- Previews are `0.x.y`, starting at 0.1.0. They are ad hoc signed, not signed or notarised by Apple, so macOS warns the first time each one is opened; the release notes explain how to open it.
- 1.0.0 will be the first release signed with a Developer ID and notarised ([#39](https://github.com/dilipbk/searchx/issues/39)).
- A tag is `v` and three numbers: `v0.1.0`, `v0.1.1`, `v0.2.0`.
- Previews are published as ordinary releases, not marked as pre-releases, so GitHub's "latest release" is always the newest one. "Check for updates" relies on that. The title says "(preview)".
- The app's `CFBundleShortVersionString` and `CFBundleVersion` are the tag's three numbers. A local build of `scripts/bundle-macos-app.sh` is 0.0.0 unless `FERROLIGHT_VERSION` is set (`FERROLIGHT_VERSION=0.1.0 scripts/bundle-macos-app.sh`).

## Cutting a preview

Once what should ship is merged into `main` and its CI is green:

```sh
git switch main
git pull
git tag v0.1.0
git push origin v0.1.0
```

The Release workflow then:

1. builds the core and the universal app (Apple silicon and Intel) from scratch, with the version from the tag, and signs it ad hoc;
2. zips it with `ditto -c -k --keepParent` as `Ferrolight-0.1.0-macOS.zip` and writes `Ferrolight-0.1.0-macOS.zip.sha256`;
3. unzips that zip and checks the app in it: the signature (`codesign --verify`, ad hoc, identifier `io.github.dilipbk.ferrolight`), both architectures (`lipo -archs`), that the Info.plist version equals the tag, and `Ferrolight --self-check`;
4. writes the release notes from `macos/release/notes-template.md` with `scripts/render-release-notes.sh`;
5. creates the GitHub release "Ferrolight 0.1.0 (preview)" with the zip, the checksum file and the notes.

It refuses a tag that is not on `main`, or that is not `v` and three numbers. If any check fails, nothing is published; fix it on `main`, then delete the tag and push it again:

```sh
git push origin :refs/tags/v0.1.0
git tag -f v0.1.0 origin/main
git push origin v0.1.0
```

Only the publishing step can write to the repository (`contents: write`, with the workflow's own token); the build runs with read access only.

## Dry run

A dry run builds and checks everything a release would and publishes nothing. Its files (the zip, the checksum file and `notes.md`) are uploaded as the `release-dry-run` artifact of the run, and the notes are shown on the run's summary page.

- **By hand:** Actions tab, Release, Run workflow, choose the branch and a version (such as 0.1.0). From the command line: `gh workflow run release.yml --ref main -f version=0.1.0`. (GitHub offers "Run workflow" only once the workflow is on `main`.)
- **On a branch:** every push of a branch that changes the Release workflow, `macos/release/` or `scripts/` runs a dry run with version 0.0.1 (not the 0.0.0 of a local build, so the Info.plist check shows the version reached the app).

To check the files of a dry run:

```sh
gh run download <run-id> -n release-dry-run -D dry-run
cd dry-run
shasum -a 256 -c Ferrolight-0.1.0-macOS.zip.sha256
ditto -x -k Ferrolight-0.1.0-macOS.zip .
plutil -extract CFBundleShortVersionString raw Ferrolight.app/Contents/Info.plist
```

## Changing the release notes

Edit `macos/release/notes-template.md`. `{{VERSION}}`, `{{ZIP}}`, `{{SHA256}}` and `{{MIN_MACOS}}` are filled in when a release is built; the minimum macOS comes from `LSMinimumSystemVersion` in the app's Info.plist. To see the result: `scripts/render-release-notes.sh 0.1.0 Ferrolight-0.1.0-macOS.zip <sha256> 14.0`.
