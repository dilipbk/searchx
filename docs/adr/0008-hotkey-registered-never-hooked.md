# The hotkey is registered, never hooked

Ferrolight's global hotkey is registered with the operating system's hotkey service (`RegisterEventHotKey` on macOS, `RegisterHotKey` on Windows), and never caught with a low-level keyboard hook. If another app already holds the keys, registration fails and Ferrolight says so and asks for other keys: at first run, in settings and in the menu. It never takes the keys some other way.

On Windows the default stays Alt+Space, the shortcut people expect from a launcher. It is often already taken: Microsoft's Copilot app, PowerToys Run, Flow Launcher and Wox all default to it, and whichever starts first gets it. When Alt+Space is taken, first run says it is used by another app, often Copilot or PowerToys Run, offers the first free choice of Win+Alt+Space, then Alt+Shift+Space, and accepts keys the person presses. Ctrl+Space is never offered: it switches the input method for Chinese and other input languages.

We chose this because a hook is unreliable and looks hostile. Windows silently removes a low-level keyboard hook that is ever slower than its timeout (at most one second), and the app is never told, so the hotkey would stop working with no sign why. A process that watches every key pressed is also the classic keylogger pattern that antivirus tools look for, which matters for an app that ships unsigned at first (ADR 0007) and already watches the clipboard.

## Considered Options

- **A hook as an opt-in mode** for keys registration cannot take: the Windows key alone, a double tap, or taking Alt+Space from the app that holds it (PowerToys Run falls back to a hook this way). Left for later, as a separate, small and signed component, if people ask for it.
- **A default other than Alt+Space:** Win+Alt+Space is rarely taken unless PowerToys Command Palette is running, but few people would think to press it. The clash handling above gives the same result for the people whose Alt+Space is taken.

## Consequences

- Windows has no equivalent of the Mac's guided step for taking over Cmd+Space from Spotlight: Ferrolight cannot take the Windows key, or a combination Windows has already claimed.
- On many Windows PCs first run will meet a taken Alt+Space, so the clash path is a main path there: it is tested and screenshot like any other first-run step.
- If another app starts first at login and takes the hotkey, Ferrolight's hotkey does not work that session. The notification-area menu shows that the keys are taken, and how to choose others.
