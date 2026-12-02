# Index the home folder by default; whole-disk indexing is an opt-in privileged helper

Indexing every file on a disk quickly needs elevated rights on all three operating systems: an administrator service to read the NTFS file table on Windows, `CAP_SYS_ADMIN` for a whole-filesystem change feed on Linux, and broad privacy grants on macOS. We decided that Ferrolight indexes the home folder by default with no elevated rights, and offers whole-disk indexing only as an opt-in that installs a small privileged helper, so that first run never asks for administrator access and the privileged code stays optional and small.

## Considered Options

- **Whole-disk index by default** (the approach of Everything): best coverage, but an administrator prompt on first run and a privileged service for every user, which is also an attack surface.
- **Rely on the operating system's own index**: no index to maintain, but it is the source of the missing and misranked results Ferrolight exists to fix.

## Consequences

Files outside the home folder are not found until the user opts in. On Windows and Linux the default mode watches a bounded set of folders and re-scans periodically, so it can lag behind changes in a way the privileged mode does not.
