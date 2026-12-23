"""Next natural contexts across the frozen 80 directions. No text output."""
import argparse
from collections import Counter
import json
from pathlib import Path

from compare_lt import request, signature
from context_controls import group
import context_lab as lab
from prose import utf16

# Fixed BEFORE evaluation. Do not extract the candidate's current word list:
# removals or additions would silently move the goalposts in later comparisons.
DIRECTIONS = {
    "ru": """
        папку=шапку сук=суп сука=супа кот=рот шкалы=скалы
        код=кот цвет=свет свет=цвет цвета=света хлева=хлеба
        балет=билет дуб=зуб том=дом часа=чая граф=град
        шутку=щётку компания=кампания кампания=компания представить=предоставить предоставиться=представиться
        эффектный=эффективный косный=костный костное=косное искусный=искусственный обед=обет
        обет=обед бал=балл балл=бал лис=лес лесу=лису
        лук=луг луг=лук враг=врач полк=волк точка=почка
        почки=точки кровь=бровь мука=рука соль=боль печатку=перчатку
    """,
    "en": """
        breed=bread litter=letter belt=bell shows=shoes right=light
        ball=bill peace=piece sea=tea peach=beach ears=eyes
        rite=write bath=breath plain=plane shop=stop meat=seat
        pan=pen bare=bear flower=flour flours=flowers breaks=brakes
        brake=break whether=weather weather=whether advise=advice advice=advise
        loose=lose steal=steel roll=role piece=peace desert=dessert
        dessert=desert serial=cereal meet=meat coarse=course waist=waste
        mussels=muscles muscles=mussels patients=patience prophet=profit pour=poor
    """,
}


def holdout(lang, raw, limit=64, *, seventh=False, eighth=False):
    if seventh and eighth:
        raise ValueError("choose one split")
    dev = list(lab.cases(lang))
    old = {b: c for _, b, c, _ in dev}
    excluded = {s.casefold() for s in lab.CONTROLS[lang]}
    excluded.update((a+w+d).casefold() for a, b, c, d in dev for w in (b, c))
    seen = excluded.copy()
    # Recreate both old draws with the same exclusions; do not remove a
    # sentence in the first draw before reconstructing the second one.
    for mapping in (old, {c: b for b, c in old.items()}):
        for a, word, d in group(raw, mapping, excluded, 128):
            seen.update((a+w+d).casefold() for w in (word, mapping[word]))

    forward = dict(pair.split("=") for pair in DIRECTIONS[lang].split())
    reverse = {b: a for a, b in forward.items()}
    if len(forward) != 40 or len(reverse) != 40:
        raise ValueError("expected 40 distinct sources and targets per language")
    for _round in range(2 if eighth else int(seventh)):
        # Freeze the previous cap even when exercising a smaller new sample.
        # Exclude both sides before assigning reciprocal directions again.
        for _ in draw(raw, seen, forward, reverse, 64):
            pass
    yield from draw(raw, seen, forward, reverse, limit)


def draw(raw, seen, forward, reverse, limit):
    counts = Counter()
    # A natural phrase can play both roles for reciprocal directions.
    # Assign it once only, with priority to the unchanged controls.
    for kind, mapping in (("clean", forward), ("injected", reverse)):
        for a, word, d in group(raw, mapping, seen, None):
            other = mapping[word]
            sides = {(a+w+d).casefold() for w in (word, other)}
            if counts[kind, word] >= limit or not sides.isdisjoint(seen):
                continue
            seen.update(sides)
            counts[kind, word] += 1
            yield kind, a, word, other, d


def evaluate(rows, candidate, baseline):
    stats = Counter()
    directions = set()
    for kind, a, original, replacement, d in rows:
        directions.add((kind, original))
        stats[kind] += 1
        marked = original if kind == "clean" else replacement
        text = a + marked + d
        results = []
        for engine, call in (("candidate", candidate), ("baseline", baseline)):
            matches = signature(text, call(text))
            slot = [values for rule, start, size, values, *_ in matches
                    if rule.endswith("_WORD_CHOICE") and start*2 == len(utf16(a))
                    and size*2 == len(utf16(marked))]
            if kind == "clean":
                stats[engine + "_clean_alerts"] += len(slot)
                # Do not let an off-target substitution disappear from
                # the control report just because one slot was sampled.
                stats[engine + "_clean_all_choices"] += sum(
                    rule.endswith("_WORD_CHOICE") for rule, *_ in matches)
                results.append(bool(slot))
            else:
                restored = any(v and v[0] == original for v in slot)
                stats[engine + "_restored"] += restored
                stats[engine + "_wrong"] += bool(slot) and not restored
                results.append(restored)
        if results[0] != results[1]:
            stats[kind + ("_added" if results[0] else "_removed")] += 1
    for kind, _ in directions:
        stats[kind + "_directions"] += 1
    return stats


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--download", action="store_true")
    mode.add_argument("--archives", type=Path)
    parser.add_argument("--candidate-port", type=int, required=True)
    parser.add_argument("--baseline-port", type=int, required=True)
    split = parser.add_mutually_exclusive_group()
    split.add_argument("--seventh", action="store_true", help="reserve the entire sixth split")
    split.add_argument("--eighth", action="store_true", help="reserve the sixth and seventh splits")
    args = parser.parse_args()
    ports = [args.candidate_port, args.baseline_port]
    if ports[0] == ports[1] or not all(0 < p <= 65535 for p in ports):
        parser.error("use distinct loopback ports")
    for code in lab.FILES:
        rows = holdout(code, lab.verified(code, args.archives), seventh=args.seventh, eighth=args.eighth)
        result = evaluate(rows, *(lambda s, p=p: request(p, code, s, False, word_choice=True)
                                  for p in ports))
        print(code, json.dumps(result), flush=True)
