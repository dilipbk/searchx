# Releasing Ferrolight

Releases are built and published by GitHub Actions (`.github/workflows/release.yml`) from a tag. Nothing is built or uploaded by hand, and no version number is edited by hand: the version comes from the tag.

## Versions

- Every release before 2.0.0 is a preview; they started at 0.1.0. On the Mac they are ad hoc signed, not signed or notarised by Apple, so macOS warns the first time each one is opened. On Windows they are not code-signed, so SmartScreen warns the first time each one runs, and Smart App Control blocks them outright (ADR 0007). The release notes explain both.
- One release holds every platform's build, with one version number: `Ferrolight-0.1.0-macOS.zip`, `Ferrolight-0.1.0-Windows-x64.zip` and `Ferrolight-0.1.0-Windows-arm64.zip`, each with a `.sha256` checksum file.
- 2.0.0 will be the first release signed with a Developer ID and notarised ([#39](https://github.com/dilipbk/searchx/issues/39)). It cannot be 1.0.0: previews are already past it, and "Check for updates" offers only a higher version.
- A tag is `v` and three numbers: `v0.1.0`, `v0.1.1`, `v0.2.0`.
- Previews are published as ordinary releases, not marked as pre-releases, so GitHub's "latest release" is always the newest one. "Check for updates" relies on that. The title says "(preview)".
- The Mac app's `CFBundleShortVersionString` and `CFBundleVersion` are the tag's three numbers. A local build of `scripts/bundle-macos-app.sh` is 0.0.0 unless `FERROLIGHT_VERSION` is set (`FERROLIGHT_VERSION=0.1.0 scripts/bundle-macos-app.sh`).
- The Windows app's product version is the tag's three numbers and its file version the same with `.0` (0.1.0.0), from `dotnet publish -p:Version=0.1.0`; "Check for updates" reads the product version. A local or CI build is 0.0.0, set in `windows/Directory.Build.props`.

## Cutting a preview

Once what should ship is merged into `main` and its CI is green:

```sh
git switch main
git pull
git tag v0.1.0
git push origin v0.1.0
```

The Release workflow then:

1. **macOS:** builds the core and the universal app (Apple silicon and Intel) from scratch, with the version from the tag, and signs it ad hoc; zips it with `ditto -c -k --keepParent` as `Ferrolight-0.1.0-macOS.zip` and writes `Ferrolight-0.1.0-macOS.zip.sha256`; unzips that zip and checks the app in it: the signature (`codesign --verify`, ad hoc, identifier `io.github.dilipbk.ferrolight`), both architectures (`lipo -archs`), that the Info.plist version equals the tag, and `Ferrolight --self-check`.
2. **Windows,** on an x64 runner and an ARM64 runner at the same time: builds the core's DLL from scratch and checks its exports and imports (`scripts/build-core-windows.ps1`, `scripts/check-core-dll.ps1`); publishes the app compiled ahead of time with the version from the tag; zips it as `Ferrolight-0.1.0-Windows-x64.zip` (or `-arm64`), holding one `Ferrolight` folder, and writes its `.sha256` (`scripts/package-windows-app.ps1`); unzips that zip and checks it (`scripts/check-windows-zip.ps1`): the checksum, the files, that `Ferrolight.exe` and the core's DLL are built for that architecture, and that `Ferrolight.exe`'s version is the tag's; then runs the unzipped app's `--self-check`, which must also say it is that version. On ARM64 the self-check runs but does not stop the release, as that runner's typed keys are unreliable ([#121](https://github.com/dilipbk/searchx/issues/121)); a warning says so and its report is kept.
3. checks the three zips against their checksum files, tests `scripts/render-release-notes.sh`, and writes the release notes from `release/notes-template.md` with it;
4. creates the GitHub release "Ferrolight 0.1.0 (preview)" with the three zips, their checksum files and the notes.

It refuses a tag that is not on `main`, or that is not `v` and three numbers. If any check fails, nothing is published; fix it on `main`, then delete the tag and push it again:

```sh
git push origin :refs/tags/v0.1.0
git tag -f v0.1.0 origin/main
git push origin v0.1.0
```

Only the publishing step can write to the repository (`contents: write`, with the workflow's own token); the builds run with read access only.

## Dry run

A dry run builds and checks everything a release would and publishes nothing. Its files (the three zips, their checksum files and `notes.md`) are uploaded as the `release-dry-run` artifact of the run, and the notes are shown on the run's summary page.

- **By hand:** Actions tab, Release, Run workflow, choose the branch and a version (such as 0.1.0). From the command line: `gh workflow run release.yml --ref main -f version=0.1.0`. (GitHub offers "Run workflow" only once the workflow is on `main`.)
- **On a branch:** every push of a branch that changes the Release workflow, `release/` or `scripts/` runs a dry run with version 0.0.1 (not the 0.0.0 of a local build, so the checks of Info.plist and of `Ferrolight.exe` show the version reached the app).

To check the files of a dry run:

```sh
gh run download <run-id> -n release-dry-run -D dry-run
cd dry-run
shasum -a 256 -c ./*.sha256
ditto -x -k Ferrolight-0.0.1-macOS.zip .
plutil -extract CFBundleShortVersionString raw Ferrolight.app/Contents/Info.plist
```

On Windows, in PowerShell, `scripts/check-windows-zip.ps1 -Zip dry-run\Ferrolight-0.0.1-Windows-x64.zip -Version 0.0.1 -Arch x64 -Out unzipped` checks a Windows zip as the workflow does.

## Changing the release notes

Edit `release/notes-template.md`, one set of notes for every platform. When a release is built, `scripts/render-release-notes.sh` fills in:

- `{{VERSION}}`;
- `{{MACOS_ZIP}}`, `{{WINDOWS_X64_ZIP}}` and `{{WINDOWS_ARM64_ZIP}}`, the zips' names;
- `{{MACOS_SHA256}}`, `{{WINDOWS_X64_SHA256}}` and `{{WINDOWS_ARM64_SHA256}}`, read from the zips' checksum files, so the notes cannot disagree with them;
- `{{MIN_MACOS}}`, from `LSMinimumSystemVersion` in the Mac app's Info.plist;
- `{{MIN_WINDOWS_BUILD}}`, from `TargetPlatformMinVersion` in `windows/src/Ferrolight.App/Ferrolight.App.csproj`.

`scripts/test-render-release-notes.sh` tests it, in CI and before each release. To see the result, make a folder with the three checksum files, then run `scripts/render-release-notes.sh 0.1.0 <folder> 26.0`.
