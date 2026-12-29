#!/usr/bin/env python3
"""Samples the patterns and words the speed gate makes realistic file names from.

Writes crates/ferrolight-core/tests/names/{programs,written}.txt; the README.md
there says what they hold and why. Needs Python 3.9 or later and nothing else.
Run it only to sample again: the gate's recorded Results change with the names.

    scripts/sample-real-names.py [DAY]

DAY is a day Wikimedia lists file names for, such as 20261227; see
https://dumps.wikimedia.org/other/mediatitles/.
"""

import collections
import gzip
import pathlib
import random
import re
import sys
import unicodedata
import urllib.request

DEBIAN = "https://deb.debian.org/debian/dists/stable/main/Contents-amd64.gz"
WIKIS = "https://dumps.wikimedia.org/other/mediatitles/{day}/{wiki}-{day}-all-titles-in-ns-6.gz"
# How much of the names people wrote comes from each Wikipedia, in percent.
SHARES = {
    "enwiki": 50, "ruwiki": 10, "dewiki": 8, "frwiki": 8, "itwiki": 6, "zhwiki": 6,
    "trwiki": 4, "jawiki": 3, "hiwiki": 3, "newiki": 1, "plwiki": 1,
}
PATTERNS = 1500
WORDS = 2500
# A program's file name found at least this often is kept as it is, as README.md.
REPEATED = 40
# Shorter runs of letters stay in the pattern, as the "py" of "main.py" does.
SHORTEST_WORD = 3
# What a pattern gives a meaning to, and what Windows allows in no name.
RESERVED = set('*^~%#\\/:?"<>|')


def lines(url):
    print("reading", url, file=sys.stderr)
    # Wikimedia answers only a client that names itself.
    request = urllib.request.Request(url, headers={"User-Agent": "sample-real-names/1.0"})
    with urllib.request.urlopen(request) as reply:
        return gzip.decompress(reply.read()).decode("utf-8", "replace").splitlines()


def usable(name):
    return (
        name != ""
        and name == name.strip(" ")
        and not name.endswith(".")
        and name.isprintable()
        and RESERVED.isdisjoint(name)
    )


def is_letter(character):
    return unicodedata.category(character)[0] in "LM"


def pattern_of(name, words):
    """`name` with each word and digit replaced by a mark; adds the words to `words`."""
    pattern = ""
    at = 0
    while at < len(name):
        end = at
        while end < len(name) and is_letter(name[end]):
            end += 1
        if end == at:
            pattern += "#" if name[at] in "0123456789" else name[at]
            at += 1
            continue
        run, at = name[at:end], end
        if not run.isascii():
            words.append(run)
            pattern += "%"
            continue
        for word in re.findall(r"[A-Z]+(?![a-z])|[A-Z]?[a-z]+", run):
            if len(word) < SHORTEST_WORD:
                pattern += word
                continue
            words.append(word.lower())
            pattern += "*" if word.islower() else "~" if word.isupper() else "^"
    return pattern


def write(file, patterns, words, generator):
    path = pathlib.Path(__file__).resolve().parent.parent
    path /= f"crates/ferrolight-core/tests/names/{file}"
    path.parent.mkdir(exist_ok=True)
    patterns = sorted(generator.sample(patterns, PATTERNS))
    words = sorted(generator.sample(words, WORDS))
    path.write_bytes("\n".join([*patterns, "", *words, ""]).encode())


def programs():
    generator = random.Random(1)
    names = [line.rsplit(None, 1)[0].rsplit("/", 1)[-1] for line in lines(DEBIAN) if line]
    # Debian puts these beside every package; other drives do not have them.
    packaging = re.compile(r"copyright$|changelog|NEWS\.Debian")
    times = collections.Counter(names)
    patterns, words = [], []
    for name in generator.sample(names, 20 * PATTERNS):
        if not name.isascii() or not usable(name) or packaging.match(name):
            continue
        stem, dot, extension = name.rpartition(".")
        if times[name] >= REPEATED:
            patterns.append(name)
        elif stem and re.fullmatch(r"[A-Za-z]{1,5}", extension):
            patterns.append(pattern_of(stem, words) + dot + extension)
        else:
            patterns.append(pattern_of(name, words))
    write("programs.txt", patterns, words, generator)


def written(day):
    generator = random.Random(2)
    patterns, words = [], []
    for wiki, share in SHARES.items():
        names = lines(WIKIS.format(day=day, wiki=wiki))[1:]
        for name in generator.choices(names, k=20 * PATTERNS * share // 100):
            stem = name.replace("_", " ").rpartition(".")[0]
            if usable(stem):
                patterns.append(pattern_of(stem, words))
    write("written.txt", patterns, words, generator)


if __name__ == "__main__":
    programs()
    written(sys.argv[1] if len(sys.argv) > 1 else "20261227")
