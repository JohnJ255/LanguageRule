"""Sixth split: hold the baseline and candidate to the same strict settings.

Only loopback checkers see the samples. Do not print the texts or store them.
The opt-in datasets and usage restrictions are documented in PROVENANCE.md.
"""
import external
import fifth
import natural
from prose import pairs

NAMES = {
    "ru": [
        "Лейвиро первым заметил дым над перевалом. Капитан поручил Лейвиро вести отряд в обход деревни.",
        "Савенни открыла мастерскую по ремонту музыкальных шкатулок. Уже к полудню сосед принёс Савенни старинную шарманку.",
        "Миртело всю ночь переписывал корабельный журнал. На рассвете боцман нашёл Миртело спящим за столом.",
        "Рунвэ отказалась выступать без репетиции. Дирижёр выделил Рунвэ полчаса перед открытием зала.",
        "Тальвени умел различать птиц по одному взмаху крыла. За советом к Тальвени приезжали даже столичные орнитологи.",
        "Эрсаво построил плот из пустых бочек. Рыбаки долго спорили с Эрсаво о прочности креплений.",
        "Нимсари зажгла фонарь и спустилась в подвал. Из темноты навстречу Нимсари шагнул незнакомец.",
        "Велтаро придумал новый способ окраски стекла. Ученики попросили Велтаро повторить опыт при дневном свете.",
    ],
    "en": [
        "Élodie V. Marceau founded the Coastal Lantern Survey Group (CLSG). At its first meeting, the CLSG appointed Élodie V. Marceau to lead a three-year study.",
        "Søren K. Lund designed a low-cost sensor for the Northern Orchard Climate Network (NOCN). The NOCN later asked Søren K. Lund to supervise field trials.",
        "Inés R. Valdés joined the Riverbank Seed Archive (RSA) as a part-time curator. A local gardener gave Inés R. Valdés a box of hand-labelled seed packets.",
        "Dvořáková and her colleagues established the Urban Sparrow Mapping Initiative (USMI). The USMI entrusted Dvořáková with its first city-wide census.",
        "Maël J. Perrin presented a solar-powered buoy to the Estuary Drift Research Panel (EDRP). The EDRP invited Maël J. Perrin back for a follow-up demonstration.",
        "Lúcia F. Nunes catalogued the hand-painted tiles in the Old Harbour Mosaic Collection (OHMC). The OHMC awarded Lúcia F. Nunes a six-month research fellowship.",
        "Márton B. Fekete built a wind-resistant shelter for the Alpine Meadow Listening Project (AMLP). Volunteers from the AMLP helped Márton B. Fekete carry it uphill.",
        "Zoë T. Havel prepared a large-print guide for the Woodland Path Access Council (WPAC). The WPAC thanked Zoë T. Havel at its year-end gathering.",
    ],
}

LITERAL = {
    "ru": [
        "Перед выходом на мороз архивист сунул папку с чертежами под шубу и поправил шапку.",
        "Стоматолог широко открыл дверь кабинета, за которой сидел рыжий кот.",
        "В кассе мне предложили билет на балет с участием приглашённой труппы.",
        "Два ломтя ржаного хлеба пастух оставил на подоконнике старого хлева.",
        "За чашкой крепкого чая мы провели у камина не меньше часа.",
        "Альпинист проверил деления шкалы высотомера и только потом подошёл к краю скалы.",
        "Полосатый кот уселся на клавиатуру и случайно стёр исходный код программы.",
        "Над котелком с кипящим супом навис сухой сук, который мы побоялись трогать.",
        "Врач в шутку посоветовал мне посадить дуб в честь появления у сына первого зуба.",
        "Рекламную кампанию перед выборами проводила небольшая местная компания.",
    ],
    "en": [
        "The baker named his sourdough starter after a rare breed of sheep from his home village.",
        "In her handwritten letter, the volunteer described the litter of kittens she had rescued.",
        "When the school bell rang, the caretaker tightened the loose belt on the workshop motor.",
        "The museum exhibit shows how leather shoes were made before the industrial revolution.",
        "The diagram on the right illustrates how solar panels convert light into electricity.",
        "The waiter brought us the bill just as a stray tennis ball rolled under our table.",
        "We drank our afternoon tea on a terrace overlooking the sea.",
        "At the beach, a vendor offered me a ripe peach and a handful of cherries.",
        "The optician adjusted the arms of my glasses so they would sit comfortably behind my ears.",
        "The pilot spotted a herd of antelope on the grassy plain below the plane.",
    ],
}

CONTROLS = (("names", NAMES), ("literal", LITERAL))


def samples(lang):
    early = set()
    pool = natural.continuation(lang, 2400, reserved=early)
    # Replay the previous prefix before slicing. fourth_from uses exactly
    # the original 1200-row pool, even though we now draw beyond that pool.
    human = fifth.next_edits(lang, pool, 480, early)[240:]
    words = list(external.words(lang, external.download(lang), 1440))[1200:]
    if len(human) != 240 or len(words) != 240:
        raise ValueError("incomplete sixth split")
    result = {"human": human, "spelling": words}
    for name in ("lantern", "lantern-typos"):
        result[name] = [(n, "contrast", *row) for n, code, *row in pairs(name) if code == lang]
    return result


if __name__ == "__main__":
    options = external.endpoints(__doc__).parse_args()
    for code in ("ru", "en"):
        fifth.evaluate(code, options, samples(code), strict_baseline=True, controls=CONTROLS)
