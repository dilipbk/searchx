# What real file names look like

`programs.txt` and `written.txt` let the speed gate (`../speed_gate.rs`) search one million names that behave like the names on real disks. No real list of a person's files is published, and one could not be kept here: file names hold people's names. So these files hold only **patterns** and single **words**, sampled apart and put together at random by the gate.

Each file is a list of patterns, an empty line, then a list of words. Both are random samples, so a common pattern or word is listed as many times as it was drawn. In a pattern:

| Mark | Stands for |
| --- | --- |
| `*` | a word |
| `^` | a word with a capital first letter |
| `~` | a word in capitals |
| `%` | a word with a character outside ASCII |
| `#` | a digit |

Everything else is part of the name. A program's file name found 40 times or more in its source, such as `README.md`, is kept as it is.

## Where they come from

| File | Sampled from | Real names there |
| --- | --- | --- |
| `programs.txt` | the files of every Debian package ([`Contents-amd64`](https://deb.debian.org/debian/dists/stable/main/)), without its own `copyright` and changelog files | 1.8 million |
| `written.txt` | the files people uploaded to eleven Wikipedias ([media titles](https://dumps.wikimedia.org/other/mediatitles/) of 27 December 2026), half of them the English one, without their extensions | 1.8 million |

Wikimedia Commons was left out. Its names average 58 characters, as it asks for a description in each; on the Wikipedias with more than 2,000 files they average 22 to 28, in every script.

## How they are mixed

The shares follow a study of 348 people's file collections, 49 million files: [What's in People's Digital File Collections?](https://arxiv.org/abs/2402.06421) (Dinneen and Julien, 2019).

| Share | Names | In the study |
| --- | --- | --- |
| 55% | `programs.txt` | development files 4 to 35%; system files and files with no extension 5 to 25% each; unidentified 6 to 9% |
| 20% | made by cameras, phones and screenshots, from a list in the gate | part of the images, 22 to 29% |
| 25% | `written.txt`, with an extension: 9 images, 11 sound, 4 documents, 1 video | the rest of the images; audio 1 to 20%; text 3 to 5%; video 0 to 1% |

How the images divide between cameras and people is a guess: the study does not say.

## How close they are

One million names made this way were compared with one million real ones in the same shares, drawn straight from the sources:

| | Real | Made |
| --- | --- | --- |
| Characters a name: average, median, longest tenth from | 19.9, 16, 35 | 19.8, 16, 36 |
| Words a name | 3.61 | 3.58 |
| Names with a digit | 47% | 46% |
| Names with a character outside ASCII | 3.8% | 3.4% |
| Different names | 72% | 76% |
| 270 Queries: median, slowest tenth from, slowest | 2.3, 4.2, 9.4 ms | 2.4, 4.4, 8.9 ms |

The times are from one Linux machine with four cores.

## To sample again

```sh
scripts/sample-real-names.py
```

The gate's recorded Results (`RESULTS`) then have to be recorded again.
