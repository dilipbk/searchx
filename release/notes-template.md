Ferrolight is a keyboard-first launcher for macOS and Windows. Press Option+Space on a Mac, or Alt+Space on Windows, type a few letters, and open an app, a file, a folder or a settings page; it also answers calculations and unit and currency conversions as you type, and keeps an encrypted clipboard history if you want one. If you mistype a name, it shows the results for the spelling you meant. It learns what you choose and puts it first next time. Everything stays on your computer: no account and no telemetry.

## This is a preview

Ferrolight {{VERSION}} is a preview. It is **not yet signed**: not signed or notarised by Apple on the Mac, and not code-signed on Windows. So both warn you the first time you open it, as described below. The first signed release will be 2.0 ([#39](https://github.com/dilipbk/searchx/issues/39)).

| Download | For |
|---|---|
| `{{MACOS_ZIP}}` | Macs with Apple silicon or Intel |
| `{{WINDOWS_X64_7Z}}`, or the larger `{{WINDOWS_X64_ZIP}}` | Windows PCs with an Intel or AMD processor (most PCs) |
| `{{WINDOWS_ARM64_7Z}}`, or the larger `{{WINDOWS_ARM64_ZIP}}` | Windows PCs with an ARM processor, such as Snapdragon |

The `.7z` and the `.zip` hold the same app. The files ending in `-symbols.zip` are for reading crash reports; you do not need them.

## macOS

### Install

1. Download `{{MACOS_ZIP}}` below and double-click it to unzip it.
2. Drag `Ferrolight.app` into your Applications folder. If you open it from somewhere else, it offers to move itself there.
3. Open it the first time as described next. After that it opens normally.

### Opening it the first time

**With System Settings:**

1. Double-click Ferrolight in Applications. macOS says it cannot verify that Ferrolight is free of malware. Click **Done** (not Move to Trash).
2. Open **System Settings > Privacy & Security** and scroll down to Security, where it says Ferrolight was blocked. Click **Open Anyway**, confirm with your password or Touch ID, then click **Open Anyway** once more.

**With the Terminal**, if you prefer, or if macOS says the app "is damaged and can't be opened":

```sh
xattr -dr com.apple.quarantine /Applications/Ferrolight.app
```

Then open Ferrolight as usual. The setup window walks you through the hotkey, folder access, clipboard history and starting at login.

### Check the download

In the Terminal, in the folder you downloaded both files to:

```sh
shasum -a 256 -c {{MACOS_ZIP}}.sha256
```

It prints `{{MACOS_ZIP}}: OK` when the download is intact. The SHA-256 checksum is:

```
{{MACOS_SHA256}}
```

### Updating from an earlier preview

Unzip the new version and open it as described above. It takes over from the Ferrolight that is running, then offers to move to Applications, where it replaces the old version and puts it in the Trash. Choose **Move to Applications**, so you do not keep two copies. Your settings, history and everything Ferrolight has learned are kept.

Because previews are not signed by Apple, every build has a different signature, and macOS may treat the update as a new app: it may ask again for access to your Desktop, Documents and Downloads folders, and ask whether Ferrolight may use its "Ferrolight clipboard history" key in your keychain. Allow both (choose **Always Allow** for the keychain) and your clipboard history stays readable. Signed releases from 2.0 on keep these permissions across updates.

### Requirements

- macOS {{MIN_MACOS}} or later. 0.2.0 is the last release for macOS 14 and 15.
- Apple silicon or Intel: this is one universal app for both.

## Windows

### Install

Nothing is installed: the app is one folder, extracted and run.

1. Download `{{WINDOWS_X64_7Z}}`, or `{{WINDOWS_ARM64_7Z}}` for a PC with an ARM processor. **Settings > System > About** shows which under "System type": "x64-based processor" or "ARM-based processor".
2. Right-click the file, choose **Extract All…**, and extract it to a folder where it can stay, such as your user folder. It holds one folder, `Ferrolight`. If Windows does not offer to extract it, install Windows' updates, or download the `.zip` of the same name instead.
3. Open the `Ferrolight` folder and double-click `Ferrolight.exe`. Open it the first time as described next.

### Opening it the first time

- **SmartScreen:** Windows says "Windows protected your PC". Click **More info**, then **Run anyway**. Windows asks once for each new version.
- **Smart App Control:** if it is on, Windows blocks Ferrolight outright, as it blocks every app that is not signed, and has no way to allow one app. **Windows Security > App & browser control > Smart App Control settings** shows whether it is on. Ferrolight cannot run there until it is signed ([#39](https://github.com/dilipbk/searchx/issues/39)).

Ferrolight then shows its setup window, which walks you through the hotkey, the folder whose files it finds, clipboard history and starting when you sign in. If another app, such as Copilot or PowerToys Run, already uses Alt+Space, setup says so and offers other keys.

### Check the download

In PowerShell, in the folder you downloaded the file to:

```powershell
Get-FileHash .\Ferrolight-{{VERSION}}-Windows-* -Algorithm SHA256
```

The hash shown, in capital letters, should equal the one in the download's `.sha256` file, given here too:

```
{{WINDOWS_X64_7Z_SHA256}}  {{WINDOWS_X64_7Z}}
{{WINDOWS_X64_SHA256}}  {{WINDOWS_X64_ZIP}}
{{WINDOWS_ARM64_7Z_SHA256}}  {{WINDOWS_ARM64_7Z}}
{{WINDOWS_ARM64_SHA256}}  {{WINDOWS_ARM64_ZIP}}
```

### Updating from an earlier preview

Quit Ferrolight from its icon in the notification area ("Quit Ferrolight"), delete the old `Ferrolight` folder, extract the new download to the same place and open `Ferrolight.exe` as described above. Your settings, history and everything Ferrolight has learned are kept in `%LOCALAPPDATA%\Ferrolight`. If Ferrolight starts when you sign in and you put it in another folder, opening it once from there updates where Windows starts it from.

### Removing it

Turn off **Start Ferrolight when you sign in** in Ferrolight's settings, quit it, then delete the `Ferrolight` folder. To remove what it kept too, delete `%LOCALAPPDATA%\Ferrolight`.

### Requirements

- Windows 11 build {{MIN_WINDOWS_BUILD}} (version 22H2) or later.
- An x64 or ARM64 processor, each with its own download. The ARM64 build is tested on GitHub's ARM64 runners only: no ARM64 PC has checked it yet.
