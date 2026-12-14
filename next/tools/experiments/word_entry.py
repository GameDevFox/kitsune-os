#!/usr/bin/env python3
"""Typing words by the letters a controller's buttons give, the user's idea of 2026-12-12.

Each of a few letters has a button; every other letter is typed with a wild button (or one
of two: a vowel wild and a consonant wild). The word typed is then a pattern, and the
dictionary's words with that pattern are listed, commonest first, to pick from by jump code.
A wild never stands for a button's letter, which would have been typed as itself.

This compares sets of button letters by where the word meant lands in its list: first, or
in the top 4, a jump code away. It scores every set over the whole dictionary, weighted by
how often each word is used, and over hand-picked words, common to obscure, and edge cases.

    python3 tools/experiments/word_entry.py <frequency list>

The list is "word count" a line, commonest first, such as Hermit Dave's FrequencyWords
en_50k.txt (OpenSubtitles 2018). It isn't kept in the repo.
"""

import random
import string
import sys
from collections import defaultdict

DICTIONARY_WORDS = 50_000
LETTERS = 8
MORE_LETTERS = 12
TOP = 4
VOWELS = set("aeiou")
RANDOM_SETS = 3
SEARCH_RESTARTS = 3
EXAMPLES = ["garden", "lynx", "cat"]

WORDS = {
    "common": ["the", "and", "you", "time", "people", "house", "water"],
    "medium": ["garden", "window", "blanket", "rhythm", "triangle", "orchestra", "volcano", "lantern"],
    "obscure": ["lynx", "zephyr", "fjord", "sphinx"],
    "edge": ["a", "i", "letter", "coffee", "cat", "cot", "cut", "international", "tea", "state", "jazz", "quiz", "faced", "beach"],
}


def load(path):
    words = []
    for line in open(path):
        word, count = line.split()
        if word.isascii() and word.isalpha() and word.islower():
            words.append((word, int(count)))
        if len(words) == DICTIONARY_WORDS:
            break
    return words


def pattern(word, letters, split_wild):
    if split_wild:
        return "".join(c if c in letters else ("V" if c in VOWELS else "C") for c in word)
    return "".join(c if c in letters else "*" for c in word)


class Scheme:
    """A set of button letters, and the dictionary's lists under it."""

    def __init__(self, words, letters, split_wild=False):
        self.letters, self.split_wild = set(letters), split_wild
        self.groups = defaultdict(list)
        for word, count in words:
            self.groups[pattern(word, self.letters, split_wild)].append(word)
        # Each list is commonest first already, as the dictionary is.
        self.rank = {word: place + 1 for group in self.groups.values() for place, word in enumerate(group)}

    def listed(self, word):
        return self.groups[pattern(word, self.letters, self.split_wild)]

    def score(self, words, total):
        """Usage-weighted: the share typed first, and in the top 4."""
        first = sum(count for word, count in words if self.rank[word] == 1) / total
        top = sum(count for word, count in words if self.rank[word] <= TOP) / total
        return first, top

    def median_list(self, words):
        """The list's length for the word typed, the middle one by usage."""
        sizes = sorted((len(self.listed(word)), count) for word, count in words)
        half, seen = sum(count for _, count in sizes) / 2, 0
        for size, count in sizes:
            seen += count
            if seen >= half:
                return size


def letter_order(words):
    counts = defaultdict(int)
    for word, count in words:
        for c in word:
            counts[c] += count
    return sorted(string.ascii_lowercase, key=lambda c: -counts[c])


def search(words, total, size, split_wild, seed):
    """Swaps letters in and out while any swap puts more words first."""
    generator = random.Random(seed)
    letters = set(generator.sample(string.ascii_lowercase, size))
    best = Scheme(words, letters, split_wild).score(words, total)[0]
    improved = True
    while improved:
        improved = False
        for out in sorted(letters):
            for into in sorted(set(string.ascii_lowercase) - letters):
                trial = letters - {out} | {into}
                score = Scheme(words, trial, split_wild).score(words, total)[0]
                if score > best:
                    letters, best, improved = trial, score, True
                    break
            if improved:
                break
    return "".join(sorted(letters))


def main():
    words = load(sys.argv[1])
    total = sum(count for _, count in words)
    order = letter_order(words)
    sets = {
        "most common 8": "".join(order[:LETTERS]),
        "least common 8": "".join(order[-LETTERS:]),
        "a to h": "abcdefgh",
    }
    generator = random.Random(1)
    for index in range(RANDOM_SETS):
        sets[f"random {index + 1}"] = "".join(sorted(generator.sample(string.ascii_lowercase, LETTERS)))
    found = [search(words, total, LETTERS, False, seed) for seed in range(SEARCH_RESTARTS)]
    best = max(found, key=lambda letters: Scheme(words, letters).score(words, total)[0])
    sets["best 8 found"] = best
    schemes = {name: (letters, False) for name, letters in sets.items()}
    schemes["most common 8, two wilds"] = (sets["most common 8"], True)
    schemes["best 8, two wilds"] = (search(words, total, LETTERS, True, 0), True)
    schemes["most common 12"] = ("".join(order[:MORE_LETTERS]), False)
    schemes["best 12 found"] = (search(words, total, MORE_LETTERS, False, 0), False)

    print(f"Dictionary: the {len(words):,} commonest words. Letters by use: {''.join(order)}")
    print(f"Searches for the best 8 from {SEARCH_RESTARTS} starts found: {', '.join(found)}\n")
    print(f"{'scheme':28} {'letters':14} {'first':>6} {'top 4':>6} {'median list':>11}")
    built = {}
    for name, (letters, split_wild) in schemes.items():
        scheme = Scheme(words, letters, split_wild)
        built[name] = scheme
        first, top = scheme.score(words, total)
        shown = "".join(sorted(letters))
        print(f"{name:28} {shown:14} {first:6.1%} {top:6.1%} {scheme.median_list(words):11}")

    print("\nThe word's place in its list, and the list's length, as place/length:\n")
    names = list(schemes)
    print(f"{'word':14}" + "".join(f"{index + 1:>9}" for index in range(len(names))))
    for tier, tier_words in WORDS.items():
        print(f"-- {tier}")
        for word in tier_words:
            cells = "".join(f"{f'{scheme.rank[word]}/{len(scheme.listed(word))}':>9}" for scheme in built.values())
            print(f"{word:14}{cells}")
    print("\nColumns: " + "; ".join(f"{index + 1} {name}" for index, name in enumerate(names)))

    for word in EXAMPLES:
        print(f"\n{word}:")
        for name in ["most common 8", "best 8 found", "best 8, two wilds"]:
            scheme = built[name]
            listed = scheme.listed(word)
            typed = pattern(word, scheme.letters, scheme.split_wild)
            print(f"  {name:20} typed {typed:10} {len(listed):5} words: {' '.join(listed[:8])}")


if __name__ == "__main__":
    main()
