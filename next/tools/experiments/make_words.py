#!/usr/bin/env python3
"""Makes the dictionary the kernel types words from: the TaigaFS file `words`, one word a
line, commonest first. The user's choice of 2026-12-12, over the OpenSubtitles list it was
made from before, which was spoken English, with subtitle OCR errors ("couid"), words run
together ("areyou") and TV characters' names, and without written words such as "url".

Words come in wordfreq's order, a blend of Wikipedia, news, books, the web, subtitles and
social media, and only those SCOWL accepts, the word list spell checkers are made from,
which keeps out wordfreq's typos and web noise. Lowercased, so names and abbreviations
count: "monday", "london", "pdf".

    uv run --no-project --with wordfreq python3 tools/experiments/make_words.py <scowl>/final <out> [--counts]
    cargo upload file <out> words

SCOWL is at http://wordlist.aspell.net, its 2020.12.07 release used first. With --counts,
each line also has wordfreq's count per billion words, for tools/experiments/letter_search.
Neither list is in the repo, nor is what this makes.
"""

import re
import sys
from pathlib import Path

import wordfreq

WORDS = 50_000
LANGUAGE = "en"
# wordfreq's bigger list, which goes down to rarer words than its default.
WORDLIST = "large"
# More than the dictionary keeps, as some are left out.
CANDIDATES = 400_000
PER_BILLION = 1e9
# SCOWL's size: 60 is what its own spell checkers' default dictionaries use.
SCOWL_SIZE = 60
SCOWL_SPELLINGS = ("english", "american")
SCOWL_KINDS = ("words", "upper", "proper-names", "abbreviations")
SCOWL_FILE = re.compile(r"([a-z_0-9]+)-([a-z-]+)\.(\d+)$")
SCOWL_ENCODING = "latin-1"


def accepted(final):
    """SCOWL's words, lowercased, of its kinds and spellings up to its size."""
    words = set()
    for path in Path(final).iterdir():
        match = SCOWL_FILE.match(path.name)
        if match and match[1] in SCOWL_SPELLINGS and match[2] in SCOWL_KINDS and int(match[3]) <= SCOWL_SIZE:
            words.update(line.strip().lower() for line in path.read_text(encoding=SCOWL_ENCODING).splitlines())
    return words


def main():
    final, out = sys.argv[1], sys.argv[2]
    counts = "--counts" in sys.argv[3:]
    spelled = accepted(final)
    words = []
    for word in wordfreq.top_n_list(LANGUAGE, CANDIDATES, wordlist=WORDLIST):
        if word.isascii() and word.isalpha() and word.islower() and word in spelled:
            words.append(word)
            if len(words) == WORDS:
                break
    with open(out, "w") as file:
        for word in words:
            line = f"{word} {wordfreq.word_frequency(word, LANGUAGE, wordlist=WORDLIST) * PER_BILLION:.1f}" if counts else word
            file.write(line + "\n")
    print(f"{len(words):,} words, {sum(len(word) + 1 for word in words):,} bytes without counts")


if __name__ == "__main__":
    main()
