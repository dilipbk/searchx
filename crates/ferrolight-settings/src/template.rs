//! The settings file written when there is none: every setting at its
//! default, with a comment saying what it does and what it can be.

use crate::hotkey::{default_hotkey, SPELLING};

/// The text of a settings file listing every setting at its default.
pub(crate) fn template() -> String {
    let modifiers = SPELLING.written().join(", ");
    let hotkey = default_hotkey();
    let app = if cfg!(target_os = "macos") {
        "/System/Applications/Calculator.app"
    } else if cfg!(windows) {
        "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"
    } else {
        "/usr/share/applications/org.gnome.Calculator.desktop"
    };
    format!(
        r#"# Ferrolight settings
#
# Edit this file in any text editor, or use Ferrolight's settings window, which
# changes only the line of the setting you change. A setting that is missing,
# or set to something Ferrolight cannot use, has its default, as shown here.
# Lines starting with # are comments.

[general]
# The keys that show and hide Ferrolight: modifier keys ({modifiers})
# and one key (Space, A to Z, 0 to 9, or F1 to F20), joined with +.
hotkey = "{hotkey}"
# system, light or dark. system follows the computer's setting.
theme = "system"
# Start Ferrolight when you log in.
start_at_login = false
# Show a preview of the selected app, file or folder beside the results.
show_preview = false

[files]
# The folders whose files and folders Ferrolight finds by name. ~ is your
# home folder; any other folder is ~/ followed by its path, or its full path.
indexed_folders = ["~"]
# While ~ is indexed, also find what you keep elsewhere on this computer: on
# its built-in drives, leaving out the system's and programs' own folders. A USB
# or network drive is searched only if you add it above.
built_in_drives = true
# Folders inside those to leave out, with everything in them.
excluded_folders = []

[clipboard]
# Keep a history of what you copy, encrypted, on this computer only.
# Ferrolight asks the first time it starts; until then this stays unset.
# keep_history = true
# How many days an entry is kept after it was last copied, from 1 to 365.
# Pinned entries are kept until you unpin them.
keep_days = 30
# Keys of their own that show the clipboard history at once, written as the
# hotkey above is. Empty for none.
hotkey = ""

[windows]
# Find the windows you have open as you type, by their titles. Typing /window
# lists them all either way.
show_in_search = true
# Keys of their own that list your open windows at once, written as the hotkey
# above is. Empty for none.
hotkey = ""

[web]
# The search engine for the "Search the web for" row: google, duckduckgo,
# bing, brave, ecosia or kagi. Nothing is sent until you choose that row.
search_engine = "google"

[privacy]
# Download public exchange rates once a day, for converting currencies. This
# is one of only two times Ferrolight connects to the internet; the other is
# Check for updates, and only when you choose it.
download_exchange_rates = true

# An app, file, folder, settings page or command can have a keyword, which finds
# it at once, keys that open it from any app, or both. Set them in Ferrolight,
# which knows what to write as its item. Quicklinks and Snippets below can have
# them too.
#
# [[items]]
# name = "Calculator"
# kind = "app"
# item = "{app}"
# keyword = "calc"
# hotkey = "{modifier}+Shift+C"
#
# Quicklinks open a site or an app by a keyword: with these, "g rust" searches
# Google for rust. Six come with Ferrolight: g, ddg, yt, w, gh and maps. To
# change them, write your own list at the end of this file, which then is the
# whole list. {{query}} is what you type after the keyword.
#
# [[web.quicklinks]]
# name = "Google"
# keyword = "g"
# address = "https://www.google.com/search?q={{query}}"
#
# A Snippet is a text you paste by its name, its keyword or its hotkey. This file
# is not encrypted, so do not keep passwords in it. {{date}}, {{time}}, {{isodate}}
# and {{clipboard}} are filled in when it is pasted; \{{date}} stays as {{date}},
# and \\{{date}} is one \ and the date.
#
# [[snippets]]
# name = "Address"
# text = """
# 12 Example Street
# Kathmandu"""
# keyword = "addr"
# hotkey = "{modifier}+Shift+A"
"#,
        modifier = SPELLING.names[1],
    )
}
