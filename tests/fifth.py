"""Disjoint fifth split and targeted contrasts. No corpus material in the report."""
from collections import Counter
import json

from compare_lt import request, signature
import external
import natural
from prose import pairs

# Authored controls. No injected change; count every alert, including style.
CLEAN = {
    "ru": [
        "На верхнюю полку, рядом с шапкой, я положил папку с выкройками.",
        "Старый кот точил когти о толстый сук яблони.",
        "В луче света блеснули деления шкалы барометра.",
        "Как только включили верхний свет, я разглядел настоящий цвет ткани.",
        "У дверей хлева лежала старая пастушья сука.",
        "В театральной кассе я купил последний билет на балет.",
        "Кот наступил на клавиатуру, пока я набирал код доступа.",
        "В честь рождения сына граф посадил у ворот молодой дуб.",
        "Перед уходом из дома я сунул в рюкзак первый том романа.",
        "На обед и чашку чая нам отвели всего четверть часа.",
        "За эту шутку жюри сняло с команды один балл.",
        "К утру небо стало цвета мокрого асфальта.",
    ],
    "en": [
        "The breeder's letter said it was the first litter of that breed born on the island.",
        "His belt hung loose around his waist.",
        "Both evening shows ended right on time.",
        "By the time the waiter brought the bill, the children had lost their ball.",
        "For a little peace and quiet, I took my cup of tea out onto the porch.",
        "We split a ripe peach and watched the sun sink into the sea.",
        "The rabbit closed its eyes but kept its ears upright.",
        "The priest asked me to write a short account of the rite.",
        "Take a deep breath before you step into the ice bath.",
        "From the plane we could see cattle grazing on the plain.",
        "I asked the driver to stop at the little shop on the corner.",
        "Leave the meat in the pan until both sides are brown.",
    ],
}
NAMES = {
    "ru": [
        "Ирвенна зажгла фонарь. На обратном пути Ирвенна заметила у воды чьи-то следы.",
        "Кельнар вытащил из кармана латунный ключ. Только у самой двери Кельнар понял, что замок сменили.",
        "Элвика работала в портовой пекарне. Каждую пятницу Элвика оставляла на подоконнике булочку "
        "для старого моряка. Однажды вместо булочки она нашла там жемчужину.",
        "Брельт первым услышал колокольный звон. Пока остальные собирали вещи, Брельт успел оседлать двух лошадей.",
    ],
    "en": [
        "Vellira unfolded the map on the kitchen table. In the pale morning light, "
        "Vellira could just make out a path through the marsh.",
        "Orveth had never seen snow before. By lunchtime Orveth had built a small fortress in the garden.",
        "Nelmara kept the blue bottle on a shelf above the stove. Nobody knew what was inside. "
        "Even Nelmara had forgotten where it came from.",
        "Tavrin arrived at the station an hour early. While the porter fetched a trolley, "
        "Tavrin bought a newspaper and a bag of roasted almonds.",
    ],
}


def reserve(rows):
    return {(a + word + d).casefold() for _, _, a, b, c, d in rows for word in (b, c)}


def human(lang):
    pool = natural.continuation(lang, 1200)
    injected = natural.fourth_from(lang, pool)["injected"]
    # Fourth used a subset of corrected sides as the basis of injected
    # errors. Reserve the corresponding original edits AND both new texts.
    ids = {row[0] for row in injected}
    seen = reserve(pool[:480] + injected + [r for r in pool if r[0] in ids])
    result = []
    for row in pool[480:]:
        sides = reserve([row])
        if row[0] not in ids and sides.isdisjoint(seen):
            result.append(row)
            seen.update(sides)
            if len(result) == 240:
                return result
    raise ValueError("incomplete fifth split")


def samples(lang):
    edits = human(lang)
    words = list(external.words(lang, external.download(lang), 1200))[960:]
    if len(words) != 240:
        raise ValueError("incomplete word sample")
    return {"human": edits, "spelling": words,
            "selection": [(n, "choice", *row) for n, code, *row in pairs("selection") if code == lang]}


def evaluate(lang, args, samples):
    # Reuse loopback port validation and the previous build verbatim.
    default, baseline = external.local_checks(lang, args)
    counts = Counter()
    control_ids = Counter()

    def check(text, ref):
        hits = default(text, True) if ref else request(args.candidate_port, lang, text, False, word_choice=True)
        if text in targets:
            control_ids.update(("lt" if ref else "lr", m["rule"]["id"]) for m in hits)
        if not ref:
            counts["choice"] += sum(m["rule"]["category"]["id"] == "WORD_CHOICE" for m in hits)
        return hits

    targets = set()
    for task, sample in samples.items():
        counts.clear()
        targets = {a+c+d for _, _, a, _, c, d in sample}
        control_ids.clear()
        metrics = external.measure(sample, check, baseline)
        metrics.update(choice_messages=counts["choice"])
        metrics["control_ids"] = {key: Counter({rule: n for (who, rule), n in control_ids.items()
                                               if who == key}).most_common(8) for key in ("lt", "lr")}
        print("result", lang, task, json.dumps(metrics), flush=True)
    targets.clear()
    for name, data in (("clean", CLEAN), ("names", NAMES)):
        counts.clear()
        for text in data[lang]:
            for key, call in (("lt", lambda t: check(t, True)), ("lr", lambda t: check(t, False)),
                              ("baseline", baseline)):
                if call is not None:
                    hits = signature(text, call(text))
                    counts[key + "_alerts"] += bool(hits)
                    counts[key + "_messages"] += len(hits)
        print("controls", lang, name, json.dumps(counts), flush=True)


if __name__ == "__main__":
    options = external.endpoints(__doc__).parse_args()
    for code in ("ru", "en"):
        evaluate(code, options, samples(code))
