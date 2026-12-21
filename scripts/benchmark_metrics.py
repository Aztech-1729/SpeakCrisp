"""Deterministic word-level ASR diagnostics; reviewed aliases are opt-in."""

import unicodedata


def words(text):
    parts = []
    for char in unicodedata.normalize("NFC", text.casefold()):
        category = unicodedata.category(char)
        if category == "Nd":
            parts.append(str(unicodedata.decimal(char)))
        elif category[0] in "LMN":
            parts.append(char)
        elif char not in "'’" and category != "Cf":
            parts.append(" ")
    return "".join(parts).split()


def script(word):
    devanagari = any("\u0900" <= c <= "\u097f" for c in word)
    latin = any("LATIN" in unicodedata.name(c, "") for c in word)
    if devanagari and latin:
        return "mixed"
    if devanagari:
        return "devanagari"
    if latin:
        return "latin"
    return "other"


def reviewed_aliases(reference, aliases):
    """Allow only explicit, single-token, cross-script equivalences.

    Aliases are scoped to a reference clip; never infer them from a hypothesis.
    Reject aliases that overlap another distinct reference word.
    """
    ref = set(words(reference))
    result = {}
    owners = {}
    if not isinstance(aliases, dict):
        raise ValueError("aliases must be a mapping from reference words to lists")
    for key, values in aliases.items():
        tokens = words(key)
        if len(tokens) != 1 or tokens[0] not in ref or not isinstance(values, list):
            raise ValueError(f"invalid reference alias key: {key!r}")
        token = tokens[0]
        for value in values:
            alt = words(value)
            if len(alt) != 1 or {script(token), script(alt[0])} != {"latin", "devanagari"}:
                raise ValueError(f"alias must be one cross-script word: {value!r}")
            other = alt[0]
            if other in ref or (other in owners and owners[other] != token):
                raise ValueError(f"ambiguous alias: {value!r}")
            owners[other] = token
            result.setdefault(token, set()).add(other)
    return result


def align(reference, actual, aliases=None):
    """Levenshtein alignment; deterministic ties prefer diagonal, delete, insert."""
    ref, hyp = words(reference), words(actual)
    aliases = reviewed_aliases(reference, aliases or {})
    n, m = len(ref), len(hyp)
    distance = [[0] * (m + 1) for _ in range(n + 1)]
    steps = [[None] * (m + 1) for _ in range(n + 1)]
    for i in range(1, n + 1):
        distance[i][0], steps[i][0] = i, "deletions"
    for j in range(1, m + 1):
        distance[0][j], steps[0][j] = j, "insertions"
    for i in range(1, n + 1):
        for j in range(1, m + 1):
            equal = ref[i - 1] == hyp[j - 1] or hyp[j - 1] in aliases.get(ref[i - 1], ())
            choices = (
                (distance[i - 1][j - 1] + (not equal), "correct" if equal else "substitutions"),
                (distance[i - 1][j] + 1, "deletions"),
                (distance[i][j - 1] + 1, "insertions"),
            )
            distance[i][j], steps[i][j] = min(choices, key=lambda item: item[0])
    counts = dict(substitutions=0, deletions=0, insertions=0, correct=0)
    by_script = {}
    edits = []
    i, j = n, m
    while i or j:
        op = steps[i][j]
        expected = ref[i - 1] if op != "insertions" else None
        heard = hyp[j - 1] if op != "deletions" else None
        counts[op] += 1
        bucket = script(expected if expected is not None else heard)
        item = by_script.setdefault(bucket, dict(words=0, substitutions=0, deletions=0, insertions=0, correct=0))
        item["words"] += int(expected is not None)
        item[op] += 1
        edits.append(dict(op=op, reference=expected, hypothesis=heard))
        i -= int(expected is not None)
        j -= int(heard is not None)
    return dict(errors=distance[n][m], words=n, **counts,
                by_script=by_script, edits=list(reversed(edits)),
                alias_reference_words=sum(token in aliases for token in ref))


def word_errors(reference, actual):
    result = align(reference, actual)
    return result["errors"], result["words"]
