#!/usr/bin/env python3
"""The word-typing experiment with a shift layer, the user's idea of 2026-12-12.

As in word_entry.py, each base letter has a button and must be typed as itself, and a wild
stands for any other letter. Holding a shift button gives rarer letters on the same
buttons, and those are optional: typed, one narrows the list to words with that letter
there; skipped with a wild, it's as if there were no shift. A typist is scored three ways:
always typing the word's shift letters, never, and sometimes, half of them, picked by a
seeded random generator so the run is the same each time.

    python3 tools/experiments/word_shift.py <frequency list>
"""

import random
import string
import sys
from collections import defaultdict

from word_entry import load, letter_order

BASE = "aehnorst"
LETTERS = 8
TOP = 4
SEED = 12
WORDS = ["lynx", "jazz", "quiz", "fjord", "zephyr", "sphinx", "cat", "cot", "cut", "garden", "letter", "the", "you"]
EXAMPLES = ["lynx", "jazz", "cat"]


def base_pattern(word):
    return "".join(c if c in BASE else "*" for c in word)


class Layer:
    """A shift layer's letters, over the dictionary's lists under the base letters."""

    def __init__(self, words, shift):
        self.shift = set(shift)
        self.groups = defaultdict(list)
        for word, _ in words:
            self.groups[base_pattern(word)].append(word)

    def typed(self, word, how, generator):
        """The places of the word's shift letters the typist types."""
        places = [index for index, c in enumerate(word) if c in self.shift]
        if how == "always":
            return places
        if how == "never":
            return []
        half = len(places) // 2 + (len(places) % 2 and generator.random() < 0.5)
        return sorted(generator.sample(places, half))

    def listed(self, word, places):
        """The words it could be, commonest first: its base pattern, and its typed letters."""
        return [other for other in self.groups[base_pattern(word)] if all(other[place] == word[place] for place in places)]

    def rank(self, word, places, most=None):
        """Its place in its list, counting no further than `most`."""
        rank = 1
        for other in self.groups[base_pattern(word)]:
            if other == word:
                return rank
            if all(other[place] == word[place] for place in places):
                rank += 1
                if most and rank > most:
                    return rank
        return rank

    def score(self, words, total, how):
        generator = random.Random(SEED)
        first = top = 0
        for word, count in words:
            rank = self.rank(word, self.typed(word, how, generator), TOP)
            first += count * (rank == 1)
            top += count * (rank <= TOP)
        return first / total, top / total


def search(words, total, start):
    """Swaps shift letters while any swap puts more words first, typing them always."""
    letters = set(start)
    spare = set(string.ascii_lowercase) - set(BASE)
    best = Layer(words, letters).score(words, total, "always")[0]
    improved = True
    while improved:
        improved = False
        for out in sorted(letters):
            for into in sorted(spare - letters):
                trial = letters - {out} | {into}
                score = Layer(words, trial).score(words, total, "always")[0]
                if score > best:
                    letters, best, improved = trial, score, True
                    break
            if improved:
                break
    return "".join(sorted(letters))


def main():
    words = load(sys.argv[1])
    total = sum(count for _, count in words)
    rest = [c for c in letter_order(words) if c not in BASE]
    layers = {"none": "", "rarest 8": "".join(rest[-LETTERS:]), "guessed": "bjkvwxyz", "next commonest 8": "".join(rest[:LETTERS])}
    layers["best 8 found"] = search(words, total, layers["guessed"])
    hows = ["never", "sometimes", "always"]

    print(f"Base letters, always typed: {BASE}. Shift letters, typed {', '.join(hows)}.\n")
    print(f"{'shift layer':18} {'letters':10}" + "".join(f"{how + ' first/top 4':>24}" for how in hows))
    built = {}
    for name, letters in layers.items():
        layer = Layer(words, letters)
        built[name] = layer
        cells = "".join(f"{'{:.1%} / {:.1%}'.format(*layer.score(words, total, how)):>24}" for how in hows)
        print(f"{name:18} {''.join(sorted(letters)):10}{cells}")

    print("\nThe word's place in its list, and the list's length, under the best layer found:\n")
    layer = built["best 8 found"]
    print(f"{'word':10}" + "".join(f"{how:>12}" for how in hows))
    for word in WORDS:
        cells = ""
        for how in hows:
            places = layer.typed(word, how, random.Random(SEED))
            cells += f"{f'{layer.rank(word, places)}/{len(layer.listed(word, places))}':>12}"
        print(f"{word:10}{cells}")

    for word in EXAMPLES:
        print(f"\n{word}:")
        for how in hows:
            places = layer.typed(word, how, random.Random(SEED))
            typed = "".join(c if c in BASE or index in places else "*" for index, c in enumerate(word))
            listed = layer.listed(word, places)
            print(f"  {how:10} typed {typed:8} {len(listed):5} words: {' '.join(listed[:8])}")


if __name__ == "__main__":
    main()
