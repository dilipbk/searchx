# "Check for updates" asks GitHub, only when the person chooses it

v1 promised one network request: the daily download of public exchange rates. "Check for updates" needs a second. We allow it as a second exception, under stricter terms than the first: it is made only when the person chooses "Check for Updates…", never on its own (not at launch, not on a timer), and it sends nothing but the request itself, a plain GET for the latest release of Ferrolight's repository on GitHub Releases, with no account, no token, no cookies and no identifiers. GitHub sees the address it comes from, as any website the person opens would. The core reads the answer and decides whether it is newer than the running version (ADR 0004); the app only does the request and shows what the core decided.

A newer version is offered as a link to its release page, opened in the browser. Nothing is downloaded or installed by Ferrolight: that waits for signed releases and the opt-in automatic check listed under Next.

## Considered Options

- **No request at all:** "Check for updates" would only open the Releases page in the browser, keeping v1 to one network request. Turned down because the person would have to find their own version and compare it with the page by eye, which is the very thing the action is for, and the request we allow is no more than what opening that page sends.
- **An automatic check at launch or once a day:** what most apps do, but it would contact GitHub without being asked. It stays an opt-in feature for later.

## Consequences

The network promise now names two requests, and each is listed where the promise is made (`CLAUDE.md` and `docs/FEATURES.md`). The address asked is kept in one place, in the core; it names the repository as `dilipbk/searchx`, and GitHub redirects API requests for a renamed repository to its new name, so a build released before the rename to `ferrolight` keeps finding releases after it, as long as no new repository takes the old name.
