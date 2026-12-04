Ferrolight is a keyboard-first launcher for the Mac. Press Option+Space, type a few letters, and open an app, a file, a folder or a System Settings page; it also answers calculations and unit and currency conversions as you type, and keeps an encrypted clipboard history if you want one. It learns what you choose and puts it first next time. Everything stays on your Mac: no account and no telemetry.

## This is a preview

Ferrolight {{VERSION}} is a preview. It is **not yet signed or notarised by Apple**, so macOS warns you the first time you open it. The first signed release will be 1.0, and it will open without a warning ([#39](https://github.com/dilipbk/searchx/issues/39)).

## Install

1. Download `{{ZIP}}` below and double-click it to unzip it.
2. Drag `Ferrolight.app` into your Applications folder.
3. Open it the first time as described next. After that it opens normally.

## Opening it the first time

**With System Settings:**

1. Double-click Ferrolight in Applications. macOS says it cannot verify that Ferrolight is free of malware. Click **Done** (not Move to Trash).
2. Open **System Settings > Privacy & Security** and scroll down to Security, where it says Ferrolight was blocked. Click **Open Anyway**, confirm with your password or Touch ID, then click **Open Anyway** once more.

**With the Terminal**, if you prefer, or if macOS says the app "is damaged and can't be opened":

```sh
xattr -dr com.apple.quarantine /Applications/Ferrolight.app
```

Then open Ferrolight as usual. The setup window walks you through the hotkey, folder access, clipboard history and starting at login.

## Check the download

In the Terminal, in the folder you downloaded both files to:

```sh
shasum -a 256 -c {{ZIP}}.sha256
```

It prints `{{ZIP}}: OK` when the download is intact. The SHA-256 checksum is:

```
{{SHA256}}
```

## Updating from an earlier preview

Quit Ferrolight from its menu-bar icon, then replace `Ferrolight.app` in Applications with the new one and open it as described above. Your settings, history and everything Ferrolight has learned are kept.

Because previews are not signed by Apple, every build has a different signature, and macOS may treat the update as a new app: it may ask again for access to your Desktop, Documents and Downloads folders, and ask whether Ferrolight may use its "Ferrolight clipboard history" key in your keychain. Allow both (choose **Always Allow** for the keychain) and your clipboard history stays readable. Signed releases from 1.0 on keep these permissions across updates.

## Requirements

- macOS {{MIN_MACOS}} or later.
- Apple silicon or Intel: this is one universal app for both.
