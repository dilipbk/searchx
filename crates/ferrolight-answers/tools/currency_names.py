#!/usr/bin/env python3
"""Writes src/currency_names.rs: every way of writing a currency that Instant
Answers read, taken from the Unicode CLDR's English data, plus a short list of
our own.

Run at development time, never by the build, whenever CLDR or the list of
currencies in src/source.rs changes:

    python3 crates/ferrolight-answers/tools/currency_names.py

It downloads three packages of CLDR's JSON data from the npm registry, at the
pinned version below, checks each against its pinned hash and rewrites the
file. With --cldr DIR it reads the packages already unpacked in DIR instead
(DIR/cldr-core, DIR/cldr-numbers-full and DIR/cldr-localenames-full). It needs
only Python's standard library, and rustfmt to lay the file out.

From CLDR it takes, for each currency in src/source.rs:
- its English names, singular and plural ("Nepalese rupee", "Nepalese rupees"),
  and their last word alone ("rupee", "rupees") and the words before it
  ("Nepalese"), which name a currency the way a person shortens it;
- its symbols ("$", "₹", "CA$"), but only those with a character that is not
  a letter: a symbol made of letters alone ("Rs", "kr", "R", "Ft") is also a
  word or a unit ("ft" is feet), so the ones worth reading are listed by hand;
- the names of the territories that use it ("Nepal", "Japan"), with the first
  currency CLDR lists for each, and every territory's currencies, for reading
  a name several currencies share as the one of the computer's region.

CLDR data: Copyright (c) 1991-2026 Unicode, Inc. Licensed under the Unicode
License v3 (Unicode-3.0), a permissive licence; see https://www.unicode.org/license.txt.
"""

import argparse
import base64
import hashlib
import io
import json
import pathlib
import re
import subprocess
import sys
import tarfile
import unicodedata
import urllib.request

CLDR_VERSION = "49.0.0"

# Each package, with the integrity hash the npm registry publishes for it.
PACKAGES = {
    "cldr-core": "sha512-2Z2dYeDO95AbKIG9dIUdZy6DD4f0hhHjTYnaHZj/9JTQ82pX5EsJlCs2BXPWi4vd1d98MwotOivh4Uthxwri4A==",
    "cldr-numbers-full": "sha512-8Ww1u18Sbl7h8UA1tJ7pKFuzV4wKLYHk20wRJE8wewNKS0Ex83DoYawoIrLfzTGWjUt41rjrBRJv9TC3THiznA==",
    "cldr-localenames-full": "sha512-nTBCysDVK+JHb2hPhb26fJGp9+Lw0mOiqVsJ/9aTEQIduBTnghTSLgZitsM7FLa1Vjr0K0hfBQMdBgoyDxK0nQ==",
}

# The files read from each package.
FILES = {
    "currencies": ("cldr-numbers-full", "main/en/currencies.json"),
    "territories": ("cldr-localenames-full", "main/en/territories.json"),
    "currency_data": ("cldr-core", "supplemental/currencyData.json"),
    "territory_info": ("cldr-core", "supplemental/territoryInfo.json"),
}

CRATE = pathlib.Path(__file__).resolve().parent.parent
SOURCE = CRATE / "src" / "source.rs"
OUTPUT = CRATE / "src" / "currency_names.rs"

# The currency a name several currencies share means when the computer's region
# uses none of them: the first of these that the name may mean. A name none of
# these fits means the currency used by the most people, by CLDR's population
# of each territory that uses it.
DEFAULTS = [
    "USD",  # dollar, dollars, $
    "INR",  # rupee, rupees, rs, rs., ₨, रु
    "MXN",  # peso, pesos
    "JPY",  # ¥ (the yen; the yuan is written CN¥)
    "CHF",  # franc, francs
]

# Every rupee, for the ways of writing "rupees" CLDR does not have.
RUPEES = ["INR", "LKR", "MUR", "NPR", "PKR", "SCR"]

# Ways of writing a currency that CLDR's English data lacks.
EXTRA = {
    "nrs": ["NPR"],  # Nepalese rupees, as written in Nepal
    "rs": RUPEES,  # also "rs." and "Rs.", read the same
    "₨": RUPEES,  # the rupee sign
    "रु": ["INR", "NPR"],  # rupees in Devanagari, as in Nepal and India
    "रू": ["INR", "NPR"],
    "nepali": ["NPR"],
    "nepali rupee": ["NPR"],
    "nepali rupees": ["NPR"],
    "us$": ["USD"],
    "usa": ["USD"],
    "american dollar": ["USD"],
    "american dollars": ["USD"],
    "pound sterling": ["GBP"],
    "pounds sterling": ["GBP"],
    "sterling": ["GBP"],
    "renminbi": ["CNY"],
    "rmb": ["CNY"],
}

# Names that always mean one currency, whatever else CLDR lets them mean.
ONLY = {
    "£": ["GBP"],  # the pound sterling, wherever the computer is
}

# Words CLDR gives as a currency's name that are left out, because they mean
# something else where a currency could stand: units of measure the engine
# knows, read as those. Found by asking the engine for "1 <name>" with every
# name in the table. ("rs", which it reads as ronto-seconds, is kept.)
NOT_CURRENCIES = {
    # Pounds are a mass unless the other side of the conversion is money
    # (rewrite.rs reads them); "pound sterling" and "£" are always money.
    "pound",
    "pounds",
    "dram",  # a mass; the Armenian dram is "AMD" or "Armenian dram"
    "drams",
    "sol",  # a day on Mars; the Peruvian sol is "PEN", "soles" or "Peruvian sol"
    "us",  # microseconds; the dollar is "US dollar", "US$" or "USD"
}


def read_packages(directory):
    """The JSON files, from packages unpacked in `directory` or downloaded."""
    data = {}
    archives = {}
    for name, (package, path) in FILES.items():
        if directory is not None:
            text = (pathlib.Path(directory) / package / path).read_text(encoding="utf-8")
        else:
            if package not in archives:
                archives[package] = download(package)
            member = archives[package].extractfile("package/" + path)
            text = member.read().decode("utf-8")
        data[name] = json.loads(text)
    return data


def download(package):
    url = f"https://registry.npmjs.org/{package}/-/{package}-{CLDR_VERSION}.tgz"
    with urllib.request.urlopen(url, timeout=120) as response:
        body = response.read()
    algorithm, expected = PACKAGES[package].split("-", 1)
    actual = base64.b64encode(hashlib.new(algorithm, body).digest()).decode()
    if actual != expected:
        sys.exit(f"{url}: hash {actual} is not the pinned {expected}")
    return tarfile.open(fileobj=io.BytesIO(body), mode="r:gz")


def codes_in_use():
    """The ISO 4217 codes in src/source.rs's CURRENCIES."""
    text = SOURCE.read_text(encoding="utf-8")
    block = re.search(r"const CURRENCIES: &\[&str\] = &\[(.*?)\];", text, re.S)
    if block is None:
        sys.exit(f"{SOURCE}: no CURRENCIES list")
    return re.findall(r'"([A-Z]{3})"', block.group(1))


# Characters the Query's tokens read as part of no word: a hyphen or dash
# separates words, and these are dropped, joining what is either side.
SEPARATORS = "-‐‑‒–—"
DROPPED = ".'’"


def normalise(text):
    """A name as the matcher in src/currencies.rs builds it from a Query: in
    lower case, "&" as the word "and", a hyphen or dash between words, full
    stops and apostrophes dropped, words one space apart."""
    text = text.lower().replace("&", " and ")
    for c in SEPARATORS:
        text = text.replace(c, " ")
    for c in DROPPED:
        text = text.replace(c, "")
    return " ".join(text.split())


def folded(key):
    """The key with Latin letters' accents removed ("bolívar" as "bolivar"),
    and the modifier letters some names use as apostrophes dropped."""
    out = []
    for c in key:
        if c in "ʻʼ":
            continue
        # Canonical decomposition only: "é" is "e" and an accent, while "₨"
        # stays itself rather than becoming the letters "Rs".
        parts = unicodedata.normalize("NFD", c)
        accents = all(unicodedata.combining(part) for part in parts[1:])
        base = parts[0]
        out.append(base if accents and base.isascii() and base.isalpha() else c)
    return "".join(out)


def is_usable(name):
    return not re.search(r"[0-9()/]", name)


def current(entries, codes):
    """A territory's currencies in use, in CLDR's order, among `codes`."""
    found = []
    for entry in entries:
        for code, dates in entry.items():
            if "_to" in dates or dates.get("_tender") == "false":
                continue
            if code in codes and code not in found:
                found.append(code)
    return found


def build(data, codes):
    currencies = data["currencies"]["main"]["en"]["numbers"]["currencies"]
    territory_names = data["territories"]["main"]["en"]["localeDisplayNames"]["territories"]
    regions = data["currency_data"]["supplemental"]["currencyData"]["region"]
    info = data["territory_info"]["supplemental"]["territoryInfo"]

    names = {}

    def add(key, currency_codes):
        if not key or key in NOT_CURRENCIES:
            return
        names.setdefault(key, set()).update(currency_codes)

    for code in codes:
        entry = currencies.get(code)
        if entry is None:
            sys.exit(f"CLDR has no English name for {code}")
        for field in ("displayName", "displayName-count-one", "displayName-count-other"):
            name = entry.get(field)
            if name is None or not is_usable(name):
                continue
            key = normalise(name)
            add(key, [code])
            words = key.split(" ")
            add(words[-1], [code])
            add(" ".join(words[:-1]), [code])
        for field in ("symbol", "symbol-alt-narrow", "symbol-alt-variant"):
            symbol = entry.get(field)
            if symbol is None or not is_usable(symbol):
                continue
            key = normalise(symbol)
            if key and not re.fullmatch(r"[a-z ]+", key):
                add(key, [code])

    # A territory's name means its first currency, unless a currency's own name
    # already reads the same: "Lesotho" is the loti, which CLDR lists second.
    currency_names = set(names)
    territories = {}
    population = {}
    for region, entries in regions.items():
        if not re.fullmatch(r"[A-Z]{2}", region):
            continue
        used = current(entries, codes)
        if not used:
            continue
        territories[region] = used
        people = float(info.get(region, {}).get("_population", 0))
        for code in used:
            population[code] = population.get(code, 0) + people
        for name_key, name in territory_names.items():
            if name_key == region or name_key.startswith(region + "-alt-"):
                if is_usable(name) and normalise(name) not in currency_names:
                    add(normalise(name), used[:1])

    for key, currency_codes in EXTRA.items():
        add(normalise(key), currency_codes)
    for key, currency_codes in ONLY.items():
        names[normalise(key)] = set(currency_codes)

    for key in list(names):
        variant = folded(key)
        if variant != key and variant not in names:
            names[variant] = set(names[key])

    def order(currency_codes):
        preferred = [code for code in DEFAULTS if code in currency_codes][:1]
        rest = sorted(
            (code for code in currency_codes if code not in preferred),
            key=lambda code: (-population.get(code, 0), code),
        )
        return preferred + rest

    ordered = {key: order(value) for key, value in names.items()}
    return ordered, territories


def rust_string(text):
    return json.dumps(text, ensure_ascii=False)


def rust_list(items):
    return "&[" + ", ".join(rust_string(item) for item in items) + "]"


def write(names, territories):
    keys = sorted(names, key=lambda key: key.encode("utf-8"))
    max_words = max(len(key.split(" ")) for key in keys)

    # Each set of currencies a name may mean, with the names that share it.
    shared = {}
    for key in keys:
        if len(names[key]) > 1:
            shared.setdefault(tuple(names[key]), []).append(key)
    groups = sorted(shared.items(), key=lambda group: (group[0][0], group[1]))

    lines = [
        "//! Every way of writing a currency that Instant Answers read, and the",
        "//! currencies each territory uses.",
        "//!",
        f"//! Generated by `tools/currency_names.py` from Unicode CLDR {CLDR_VERSION} (English",
        "//! currency names and symbols, territory names, each territory's currencies and",
        "//! population), plus the short lists of our own in that script. Do not edit it",
        "//! by hand: change the script and run it again.",
        "//!",
        "//! CLDR data: Copyright (c) 1991-2026 Unicode, Inc. Licensed under the Unicode",
        "//! License v3 (Unicode-3.0), a permissive licence:",
        "//! <https://www.unicode.org/license.txt>.",
        "//!",
        "//! # Names several currencies share",
        "//!",
        "//! Such a name means the currency of the computer's region when that region",
        "//! uses one of them, and otherwise the first listed: the default.",
        "//!",
        "//! | Written as | Default | Or, in a region that uses it |",
        "//! | --- | --- | --- |",
    ]
    for currency_codes, group_keys in groups:
        written = ", ".join(f"`{key}`" for key in group_keys)
        lines.append(
            f"//! | {written} | {currency_codes[0]} | {', '.join(currency_codes[1:])} |"
        )
    lines += [
        "",
        "/// The most words in a name in [`NAMES`].",
        f"pub(crate) const MAX_WORDS: usize = {max_words};",
        "",
        "/// Every way of writing a currency that is read, normalised as",
        "/// `currencies::phrases` builds a name from a Query, in the order of their",
        "/// UTF-8 bytes, each with the ISO 4217 codes of the currencies it may mean:",
        "/// the default first.",
        "pub(crate) static NAMES: &[(&str, &[&str])] = &[",
    ]
    for key in keys:
        lines.append(f"    ({rust_string(key)}, {rust_list(names[key])}),")
    lines += [
        "];",
        "",
        "/// The currencies each territory uses, by its ISO 3166 code in order, the",
        "/// first the one its name means.",
        "pub(crate) static TERRITORIES: &[(&str, &[&str])] = &[",
    ]
    for region in sorted(territories):
        lines.append(f"    ({rust_string(region)}, {rust_list(territories[region])}),")
    lines += ["];", ""]
    OUTPUT.write_text("\n".join(lines), encoding="utf-8")
    # Laid out as `cargo fmt` would, so the formatting check passes as written.
    subprocess.run(["rustfmt", "--edition", "2021", str(OUTPUT)], check=True)
    print(
        f"wrote {OUTPUT}: {len(keys)} names, {len(groups)} shared by several currencies,"
        f" {len(territories)} territories"
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--cldr", help="a folder of unpacked CLDR packages to read")
    arguments = parser.parse_args()
    names, territories = build(read_packages(arguments.cldr), codes_in_use())
    write(names, territories)


if __name__ == "__main__":
    main()
