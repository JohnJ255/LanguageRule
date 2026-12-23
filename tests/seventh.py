"""Seventh evaluation: unseen edits, spelling and independently written contrasts.

Use only with local servers. Download conditions and attribution: PROVENANCE.md.
"""
import external
import fifth
import natural
from prose import pairs

NAMES = {
    "ru": [
        "Люсари принесла на репетицию старую скрипку. Дирижёр попросил Люсари сыграть первые восемь тактов без оркестра.",
        "Капитан доверил Тэву ключ от радиорубки. До конца вахты Тэву ни разу не отошёл от приёмника.",
        "Мирэ вышла из мастерской с рулоном чертежей под мышкой. За Мирэ по пятам бежал маленький пёс.",
        "У Алвио на подоконнике расцвёл первый тюльпан. Алвио тут же позвал соседей полюбоваться цветком.",
        "Норли поручили вести протокол собрания. К вечеру на столе перед Норли лежали три исписанные тетради.",
        "Равэ поднял фонарь над головой и шагнул в пещеру. Из глубины туннеля до Равэ донёсся тихий свист.",
        "Мы встретили Дилу у кассы речного вокзала. Дилу уже успела купить билеты на утренний рейс.",
        "Сэвири научила ребят складывать бумажных журавликов. На прощание дети подарили Сэвири целую гирлянду разноцветных птиц.",
        "По просьбе Овено смотритель открыл западные ворота сада. Овено первым заметил на мокрой дорожке следы барсука.",
        "Фалу выбрала для портрета синий фон. Художник согласился с Фалу и отложил в сторону тюбик зелёной краски.",
    ],
    "en": [
        "Zoë R. Calder designed a new sign for the Pine Ridge Observatory (PRO). The PRO board asked Zoë to use a larger, high-contrast font.",
        "André J. Bellamy joined the River Trail Alliance (RTA) last spring. André now leads the RTA's twice-monthly bike rides.",
        "Lucía M. Ferrer gave the Harbor Arts Guild (HAG) a hand-painted map of the waterfront. The HAG director thanked Lucía at the opening reception.",
        "Renée K. Moreau started the Northside Seed Exchange (NSE) in a two-car garage. Renée still runs the NSE with a team of part-time volunteers.",
        "José T. Navarro brought a battery-powered radio to the Valley Search Team (VST) briefing. The VST coordinator asked José to test it near the trailhead.",
        "Chloé A. Duval submitted a six-page proposal to the Downtown Market Council (DMC). The DMC invited Chloé to present her ideas at a follow-up meeting.",
        "Søren P. Lind built a scale model for the Lakeside Railway Museum (LRM). The LRM staff helped Søren install the model in a glass-fronted case.",
        "Inés B. Rosales took the first shift at the East Bay Food Pantry (EBFP). Inés showed the other EBFP volunteers how to use the new check-in system.",
        "Márton E. Varga recorded a three-minute introduction for the Cedar Hill Orchestra (CHO). The CHO conductor asked Márton to rerecord the final sentence.",
        "Anaïs L. Mercier sent a set of close-up photographs to the Coastal Bird Survey (CBS). The CBS team credited Anaïs in its year-end report.",
    ],
}
LITERAL = {
    "ru": [
        "Секретарь положил папку с чертежами на полку, а мокрую шапку повесил у двери.",
        "Рыжий кот широко раскрыл рот и зевнул.",
        "Билет на вечерний балет остался в кармане пальто.",
        "У дверей хлева пастух остановился, чтобы съесть кусок хлеба.",
        "За два часа беседы мы выпили целый чайник чая.",
        "Геолог приложил линейку к образцу скалы и сфотографировал его на фоне измерительной шкалы.",
        "На нижней ветке старого дуба треснул сухой сук.",
        "Второй том романа я забыл дома, когда торопился на бал.",
        "Художник оценил шутку коллеги и сменил цвет щетины на рисунке зубной щётки.",
        "Наша компания разработала программу, которая проверяет код на наличие опечаток.",
        "За рекой раскинулся заливной луг, а у самой воды рос дикий лук.",
        "Кавалерийский полк разбил лагерь у леса, где по ночам выл волк.",
    ],
    "en": [
        "The breeder explained why this breed usually has such a small litter.",
        "A handwritten letter and a loaf of bread were waiting on the kitchen counter.",
        "The little brass bell hung from a loop on the shepherd's belt.",
        "The display shows which shoes are available in a wide size.",
        "Turn right at the first traffic light after the bridge.",
        "The club sent us a bill for the broken window after our ball landed in the lobby.",
        "We drank iced tea on the deck and watched the sun set over the sea.",
        "I packed a ripe peach for our afternoon at the beach.",
        "The rabbit kept its ears upright and its eyes firmly shut.",
        "From the plane, the broad coastal plain looked almost perfectly flat.",
        "Our last stop was a shop that sold bath salts and hand soap.",
        "During lunch breaks, the mechanic sketches brake pads with a pen while the weather is nice enough to sit outside.",
    ],
}
CONTROLS = (("names", NAMES), ("literal", LITERAL))


def samples(lang):
    early = set()
    pool = natural.continuation(lang, 2400, reserved=early)
    edits = fifth.next_edits(lang, pool, 720, early)
    human = edits[480:]
    words = list(external.words(lang, external.download(lang), 1680))[1440:]
    if len(human) != 240 or len(words) != 240 or not fifth.reserve(edits[:480]).isdisjoint(fifth.reserve(human)):
        raise ValueError("invalid seventh split")
    result = {"human": human, "spelling": words}
    for name in ("ridge", "ridge-typos"):
        result[name] = [(n, "contrast", *row) for n, code, *row in pairs(name) if code == lang]
    return result


if __name__ == "__main__":
    options = external.endpoints(__doc__).parse_args()
    for code in ("ru", "en"):
        fifth.evaluate(code, options, samples(code), strict_baseline=True, controls=CONTROLS)
