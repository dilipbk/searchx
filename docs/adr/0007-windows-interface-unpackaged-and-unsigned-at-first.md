# The Windows interface ships unpackaged and unsigned at first

The Windows interface (ADR 0003: WinUI 3 with C#, compiled ahead of time) supports Windows 11 22H2 (build 22621) and later, on x64 and ARM64. It is built on .NET 11 with the Windows App SDK bundled inside the app, and ships as a zip: unzip and run, with nothing to install. It is unpackaged, so it has no package identity. It keeps everything in one folder, `%LOCALAPPDATA%\Ferrolight` (settings, file index, what was learned, clipboard history), none of which roams between machines. It starts at login through the per-user `Run` registry key. Previews are not code-signed: Windows SmartScreen warns the first time each version runs, until the person chooses "More info", then "Run anyway". Signing is decided together with the Mac's Developer ID (#39).

Windows builds join the same GitHub release as the macOS build, one release per version with one version number for both, as `Ferrolight-<version>-Windows-x64.zip` and `Ferrolight-<version>-Windows-arm64.zip`, each with a checksum file. The same app is also published as a `.7z`, about 40% smaller, which File Explorer opens on an updated Windows 11 and the release notes offer first; the zip stays for a PC that cannot open it. They are published once the Windows interface reaches parity with macOS v1. Until then, every CI run keeps a Windows build as a downloadable artifact.

We chose this because it lets Windows previews ship now, the way the Mac previews do, without a certificate. Windows 10 is out of support since October 2026, and Windows 11 22H2 is the first version with a documented acrylic backdrop for a window like Ferrolight's panel.

## Considered Options

- **MSIX:** clean installs and uninstalls, package identity and a start-at-login task of its own. Turned down for now because an MSIX package installs only when signed with a certificate the machine trusts, which would rule out unsigned previews entirely.
- **A per-user installer** (Inno Setup, for example): a Start menu entry and an uninstaller without administrator rights. Left for later, alongside signing and winget. It would be no smaller than the `.7z`, and an unsigned installer is likelier to be taken for malware.
- **Signing now:** an OV code-signing certificate (about US$150–300 a year, the key in a hardware token or cloud HSM), or Azure Artifact Signing (about US$10 a month, but offered to individuals only in the USA and Canada). Neither buys instant SmartScreen trust any more: every new version builds reputation from zero. Deferred with #39.
- **Windows 10 support:** it would have meant a plain backdrop and testing on a system that no longer receives updates.

## Consequences

- An unsigned app is blocked outright by Smart App Control, which some fresh Windows 11 installs turn on, with no per-app override. The release notes say so.
- Unsigned binaries risk Microsoft Defender's machine-learning false positives, which are cleared per file and can return with each release. This is one reason the hotkey never uses a keyboard hook (ADR 0008).
- The download is several times the Mac's: the app carries WinUI, about 60 MB unzipped, which on the Mac comes with the system. It references `Microsoft.WindowsAppSDK.WinUI`, not the whole `Microsoft.WindowsAppSDK`, whose AI, machine-learning, search and widgets files it never uses (64 MB unzipped, in every release up to 1.7.0). A size limit in CI keeps them from coming back unnoticed. The measurements are in `docs/research/notes/app_size.md`.
- Moving to MSIX later changes the app's identity. With it, the data folder and start at login move, so that move needs a migration step and a release note.
- ARM64 is built and tested in CI on GitHub's ARM64 runners only. No real ARM64 machine checks it until someone has one, and the release notes say so.
- The bundled Windows App SDK is not open source: it ships under the Microsoft Software License Terms, which let its runtime files be redistributed beside the app. This is accepted with ADR 0002, which rules out GPL components, not proprietary runtimes. Its terms also say it may send Microsoft information about its use. As far as is known, that follows Windows' own diagnostic-data settings and nothing Ferrolight does. Ferrolight itself still sends nothing (ADR 0006), and the app's self-check finds no network connection of its own open at any of the moments it looks. Recorded on 2026-12-04, when the Windows app was first built.
