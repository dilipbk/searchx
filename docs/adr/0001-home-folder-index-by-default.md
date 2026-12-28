# Index the home folder and built-in drives by default; whole-disk indexing is an opt-in privileged helper

Indexing every file on a disk quickly needs elevated rights on all three operating systems: an administrator service to read the NTFS file table on Windows, `CAP_SYS_ADMIN` for a whole-filesystem change feed on Linux, and broad privacy grants on macOS. We decided that Ferrolight indexes the home folder and what the person keeps elsewhere on the computer's built-in drives by default, with no elevated rights, and offers whole-disk indexing only as an opt-in that installs a small privileged helper, so that first run never asks for administrator access and the privileged code stays optional and small.

Until 1.8.0 only the home folder was indexed by default. That missed folders people make at the top of a drive, such as `D:\Photos`, and nothing said why they were not found.

What is read outside the home folder:

- **Windows:** every drive built into the PC, by its folders. Windows' own folders, the ones programs are installed in, game libraries and other people's user folders are listed but not read, as what is in them is not the person's. A PC's own rules for hidden files apply as in the user folder.
- **macOS:** `/Users/Shared` and every built-in drive but the one macOS starts from, where nobody can make a folder outside `/Users`.
- **Neither:** a USB or network drive, which can be slow, can go away, and can be on another computer (ADR 0006). It is indexed only if the person adds it.

`files.built_in_drives` turns this off. It counts only while the home folder is indexed, so a person who chose their own folders gets only those.

## Considered Options

- **The home folder alone**: the smallest index, but a file kept anywhere else is not found, and the person has to know to add its folder.

- **Whole-disk index by default** (the approach of Everything): best coverage, but an administrator prompt on first run and a privileged service for every user, which is also an attack surface.
- **Rely on the operating system's own index**: no index to maintain, but it is the source of the missing and misranked results Ferrolight exists to fix.

## Consequences

Files the system and programs keep outside the home folder are not found. The index grows with what is on the drives: measured on Linux, a million files and folders take about 144 MB of memory and 34 MB on disk, and the slowest search over two million took 10.8 ms, which is past the 10 ms target set for one million. A folder it may not read is counted and left out. On Windows and Linux the default mode watches a bounded set of folders and re-scans periodically, so it can lag behind changes in a way the privileged mode does not.
