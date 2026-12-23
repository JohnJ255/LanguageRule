//! English selectors. Many nouns can be used attributively themselves;
//! require an actual syntactic relation as well as another, distinct cue.
use super::*;

const CUT: Slot = noun("slice|piece|loaf|crumb|chunk|heel|hunk|crust|wedge|slab|basket|roll");
const BAKE: Slot =
    verb("bake|toast|slice|cut|knead|spread|butter|break|eat|make|serve|tear|dip|smell|rise");
const BAKERY: Slot = noun("butter|jam|toast|baker|bakery|sandwich|flour|dough|yeast|oven|toaster|wheat|garlic|rye|sourdough|crust|soup|honey|loaf");
pub(super) const BREAD: &[Link] = &[
    link(prev(BAKED), earlier(CUT)),
    link(prev(BAKED), near(BAKE)),
    link(english(BAKE), near(BAKERY)),
    link(
        prev(word(
            "warm|fresh|baked|toasted|white|brown|stale|homemade|buttered|thick|soft|crusty",
        )),
        earlier(CUT),
    )
    .also(earlier(OF)),
    link(
        prev(word("fresh|warm|homemade|sliced|white|stale")),
        near(verb("bake|toast|slice|knead|butter")),
    ),
    link(prev(OF), earlier(CUT)).also(near(BAKERY)),
];

const HAND: Slot = word("handwritten|hand-written|typed|typewritten|signed|sealed|unsigned|registered|personal|official|anonymous|unopened|formal|addressed|love|thank-you|cover|certified");
const SEND: Slot = verb("post|mail|write|send|address|receive|forward|deliver|read|compose|dictate|type|sign|open|enclose|draft");
const MAIL: Slot = noun("stamp|envelope|mailbox|postbox|mailman|postman|postage|postmark|mail|sender|signature|postcard|handwriting|address|recipient|editor|correspondence|stationery|letterhead|salutation|postmaster");
const FOLD: Slot =
    verb("slip|slide|tuck|push|drop|place|put|fold|insert|seal|enclose|extract|pull|take|remove");
pub(super) const LETTER: &[Link] = &[
    // Written character, independently of the correspondence sense.
    link(complement("of|in",noun("alphabet|word|name|surname|syllable|sentence|phrase|initial")), prev(word("first|last|second|third|fourth|fifth|sixth|capital|uppercase|lowercase|silent|double|missing|final|initial|single|next|middle|only|extra"))),
    link(complement("of|in", noun("alphabet|word|surname|syllable")), earlier(verb("spell|write|read|type|print|underline|pronounce|capitalize|capitalise|omit|miss|add|remove|change|replace"))),
    link(english(SEND), complement("to|from", noun("editor|friend|mother|father|mayor|grandmother|grandfather|president|penpal|sister|brother|recipient|family"))),
    link(prev(HAND), near(MAIL)),
    link(prev(HAND), earlier(SEND)),
    link(prev(word("handwritten|typed|typewritten|signed|registered|unopened")), later(word("from|to|by"))),
    link(english(SEND), near(MAIL)),
    link(english(FOLD), later(noun("envelope|mailbox|postbox|mailbag"))),
    link(next(word("in|inside|into|from")), later(noun("envelope|mailbox|postbox"))).also(earlier(FOLD)),
    link(english(verb("address|compose|write|mail|post|sign|draft")), later(word("to|for"))).also(later(noun("editor|friend|grandmother|grandfather|mother|father|sister|brother|mayor|president|council|manager|penpal|daughter|son"))),
];

const CHIME: Slot = verb("ring|chime|toll|peal|jingle|clang|ding|tinkle|sound");
const BELL_KIND: Slot = word("church|cathedral|school|alarm|door|dinner|brass|bronze|tower|bicycle|bike|hand|service|temple|wedding|warning|summoning|opening|closing|final|first|second|last|little|golden|silver|small");
const RINGER: Slot = noun("church|clock|tower|steeple|cathedral|monastery|noon|hour|midnight|recess|lunch|class|lesson|school|cyclist|handlebar|bicycle|bike|visitor|door|gate|rope|clapper|chime|sound|peal|ringing|ding|knocker|counter|reception|waiter|service|doorstep|dinner");
pub(super) const BELL: &[Link] = &[
    link(prev(BELL_KIND), near(CHIME)),
    link(
        english(verb("ring|toll|chime|jingle|clang|strike")),
        near(RINGER),
    ),
    link(predicate(CHIME), near(RINGER)),
    link(
        predicate(verb("toll|chime|ring|peal")),
        later(word(
            "noon|midnight|twice|thrice|loudly|twelve|again|sharply|softly|faintly",
        )),
    ),
    link(
        prev(BELL_KIND),
        near(noun("clapper|ringing|chime|peal|ringer")),
    ),
];

const SHOE_KIND: Slot = word("running|walking|leather|tennis|dancing|dress|hiking|muddy|suede|wet|ballet|sports|canvas|worn|sneaker|athletic|basketball|cycling|dirty|formal|heeled|matching|comfortable");
const FOOT: Slot = noun("sole|lace|shoelace|insole|heel|foot|toe|sock|sneaker|sandal|footwear|boot|shoehorn|leather|mud|cobbler|doormat|slipper|shoe|ankle|blister");
const WEAR: Slot = verb("wear|tie|untie|lace|polish|shine|clean|wipe|remove|kick|take|put|slip|buy|brush|scrub|unlace|fasten|retie|try|fit");
pub(super) const SHOES: &[Link] = &[
    link(
        prev(SHOE_KIND),
        later(noun("size|foot|toe|heel|ankle|lace|insole|sole")),
    )
    .also(later(word(
        "small|large|tight|big|loose|narrow|wide|short|long|smaller|larger|bigger|tighter|wider",
    ))),
    link(
        prev(SHOE_KIND),
        predicate(verb("fit|pinch|rub|squeak|hurt|chafe|slip")),
    )
    .also(later(word(
        "well|tight|perfectly|comfortably|feet|foot|toes|heel|heels|ankle|blisters",
    ))),
    link(owned(), earlier(verb("tie|untie|lace|polish|unlace|shine")))
        .also(earlier(noun("lace|shoelace|knot|leather|mud|heel"))),
    link(prev(SHOE_KIND), near(FOOT)),
    link(prev(SHOE_KIND), earlier(noun("pair|size"))),
    link(
        prev(SHOE_KIND),
        earlier(verb(
            "lace|tie|untie|polish|shine|wipe|unlace|wear|kick|remove|clean",
        )),
    ),
    link(english(WEAR), near(FOOT)),
    link(english(verb("tie|untie|polish|lace|unlace|shine")), owned()),
    link(owned(), earlier(noun("lace|shoelace|sole|insole|heel"))),
    link(english(word("off|on|into|from|under|out")), earlier(WEAR)).also(near(FOOT)),
    link(english(WEAR), prev(SHOE_KIND)).also(earlier(word("on|off|up|out"))),
];

const GLOW: Slot = word("overhead|fluorescent|electric|dim|bright|faint|soft|blinding|natural|pale|harsh|dazzling|yellow|green|red|blue|amber|hallway|porch|ceiling|kitchen|bedroom|street|traffic|warning|reading|cabin|neon|infrared|ultraviolet");
const ILLUMINATE: Slot = verb("shine|glow|illuminate|flicker|blink|flash|fade|dim|stream|spill|filter|pour|glimmer|reflect|penetrate|flood|scatter|radiate|emit");
const BULB: Slot = noun("lamp|bulb|switch|electricity|ceiling|torch|flashlight|ray|beam|shaft|shadow|darkness|sun|moon|window|candle|curtain|room|kitchen|porch|bedroom|hallway|corridor|staircase|glow|sunlight|doorway");
pub(super) const LIGHT: &[Link] = &[
    link(
        english(word("on|off|out")),
        earlier(verb("flip|switch|turn|shut|put")),
    )
    .also(complement("in|by|above|over|outside", BULB)),
    link(prev(GLOW), complement("from|through", BULB)),
    link(prev(GLOW), near(ILLUMINATE)),
    link(
        prev(GLOW),
        near(verb("turn|switch|flip|leave|keep|shut|put|come|go|blow")),
    )
    .also(near(word("off|on|out"))),
    link(predicate(ILLUMINATE), near(BULB)),
    link(
        prev(OF),
        earlier(noun(
            "ray|beam|shaft|glimmer|streak|flicker|flash|source|speck",
        )),
    )
    .also(near(ILLUMINATE)),
    link(english(verb("turn|switch|shut|flip")), next(word("on|off"))).also(near(BULB)),
    link(
        prev(word("traffic|signal|warning")),
        predicate(verb("turn|change|go|flash")),
    )
    .also(later(word("green|red|yellow|amber"))),
];

const SERVICE: Slot = noun("waiter|waitress|server|cashier|restaurant|cafe|table|dessert|meal|dinner|lunch|breakfast|drink|tip|tax|receipt|menu|service|check|payment|charge|card|cash|dollar|total|customer");
const CHARGE: Slot = word("itemized|itemised|electricity|electric|phone|utility|hospital|medical|tax|restaurant|water|gas|heating|hotel|internet|outstanding|unpaid|monthly|overdue|telephone|detailed");
const PAY: Slot = verb("pay|settle|split|divide|receive|get|request|ask|bring|present|check|include|add|cover|owe|send|print|collect|charge|sign|hand");
pub(super) const BILL: &[Link] = &[
    link(complement("for", noun("meal|dinner|breakfast|lunch|service|stay|food|drink|electricity|water|gas|repair|hotel|visit")), earlier(verb("have|request|get|see|bring|send|receive|ask|pay|settle|check|print|email|split|hand|charge"))),
    link(prev(CHARGE), later(word("due|overdue|unpaid|paid|owing|payable|outstanding|expensive|cheaper|income|payment|amount|cash|deduction|invoice|charges"))),
    link(prev(CHARGE), predicate(verb("arrive|increase|rise|fall|grow|come|cost|total|double|triple|include|charge|exceed|cover"))),
    link(prev(CHARGE), near(PAY)),
    link(prev(CHARGE), near(SERVICE)),
    link(
        english(verb("pay|settle|split|divide|cover|charge|sign")),
        near(SERVICE),
    ),
    link(
        english(word("for")),
        earlier(verb("call|ask|signal|wave|pay|wait")),
    )
    .also(near(noun(
        "tax|receipt|tip|menu|dessert|lunch|service|payment|check|course|dinner|meal",
    ))),
    link(
        next(word("for|at")),
        later(noun("table|meal|room|dinner|drinks|lunch|service")),
    )
    .also(earlier(PAY)),
    link(
        predicate(verb("include|cover|come|total|amount")),
        later(noun("tax|service|tip|charge|dollar|pound|euro")),
    ),
    link(
        english(verb("split|divide|settle|pay")),
        later(word("equally|evenly|between|among|cash|card|online")),
    ),
];

const BREW: Slot =
    verb("steep|brew|strain|pour|sip|drink|serve|stir|swallow|prepare|savour|savor|refill|sweeten");
const FLAVOUR: Slot = word("herbal|green|black|mint|chamomile|camomile|jasmine|oolong|iced|peppermint|ginger|lemon|earl-grey|darjeeling|strong|hot|sweet|cold|fresh|brewed|masala|afternoon|breakfast");
pub(super) const TEA: &[Link] = &[
    link(
        english(word("in|into|with|to")),
        earlier(noun(
            "sugar|honey|lemon|milk|cream|ginger|cinnamon|mint|bergamot|sweetener",
        )),
    )
    .also(owned()),
    link(
        owned(),
        complement(
            "with",
            noun("lemon|milk|sugar|honey|mint|ginger|cinnamon|bergamot|cream"),
        ),
    )
    .also(earlier(verb(
        "take|drink|like|enjoy|prefer|order|serve|make|prepare|sweeten",
    ))),
    link(
        english(BREW),
        complement(
            "with|without",
            noun("sugar|milk|lemon|cream|honey|biscuit|scone|ice"),
        ),
    ),
    link(prev(FLAVOUR), earlier(DRINK)).also(earlier(OF)),
    link(prev(FLAVOUR), earlier(BREW)),
    link(prev(FLAVOUR), predicate(verb("steep|brew|cool|infuse"))),
    link(
        prev(FLAVOUR),
        later(word(
            "lemon|sugar|milk|honey|teapot|kettle|biscuit|biscuits|scones",
        )),
    ),
    link(english(BREW), near(DRINK)),
    link(
        english(BREW),
        later(noun(
            "sugar|milk|lemon|honey|teapot|kettle|biscuit|scone|bag|leaf",
        )),
    ),
    link(prev(OF), earlier(DRINK)).also(near(BREW)),
];

const SHORE: Slot = noun("sand|wave|shore|sea|ocean|surf|shell|seashell|sandcastle|starfish|driftwood|coast|tide|sunset|sunrise|dune|pier|seagull|lifeguard|cove|coastline|sunbather|sunbathing|swimsuit|pebble|island|crab|boardwalk");
const SANDY: Slot = word("sandy|rocky|pebbly|deserted|empty|crowded|secluded|sunny|nearby|private|public|tropical|golden|windswept|stony|beautiful|nudist|ocean|coastal|white-sand");
const COAST: Slot =
    word("on|along|at|from|down|across|by|near|onto|to|beside|off|toward|towards|over|above");
const WALK: Slot = verb("walk|stroll|run|jog|swim|sunbathe|surf|lie|relax|spread|collect|find|gather|hunt|build|wash|scatter|reach|return|camp|play|float|sit|spend|travel|go");
pub(super) const BEACH: &[Link] = &[
    link(
        prev(SANDY),
        predicate(verb(
            "stretch|extend|slope|run|lie|face|curve|border|overlook|sweep|reach|disappear",
        )),
    )
    .also(later(SHORE)),
    link(
        prev(word("sandy|rocky|pebbly|tropical|deserted")),
        complement("along|beside|by|near|below|above|on", SHORE),
    ),
    link(prev(SANDY), near(SHORE)),
    link(english(COAST), near(SHORE)).also(earlier(WALK)),
    link(
        english(COAST),
        earlier(verb("sunbathe|surf|swim|stroll|jog|camp")),
    ),
    link(
        english(COAST),
        prev(word(
            "sandy|rocky|pebbly|deserted|crowded|secluded|windswept|nudist",
        )),
    ),
    link(
        english(word("along|down|across")),
        earlier(verb("walk|stroll|run|jog|ride")),
    ),
    link(next(word("at|by|near|with")), later(SHORE)).also(earlier(COAST)),
];

const SIGHT: Slot = noun("optician|optometrist|ophthalmologist|eyesight|vision|tear|eyelid|eyelash|lens|cornea|iris|pupil|retina|goggle|eyedrop|chart|blindfold|blindness|glare|sunlight");
const BLINK: Slot = verb("blink|squint|strain|dilate|widen|focus|rub|close|cover|shield|open|shut|wipe|protect|examine|dry|roll|squeeze|keep");
pub(super) const EYES: &[Link] = &[
    link(
        owned(),
        complement(
            "against|from|to",
            noun("glare|sunlight|sun|light|brightness|screen|darkness"),
        ),
    )
    .also(earlier(BLINK)),
    link(
        prev(word(
            "blue|brown|green|hazel|grey|gray|dark|bright|watery|bloodshot|tired",
        )),
        predicate(verb(
            "wink|blink|gaze|stare|sparkle|glow|glitter|twinkle|glisten|squint|shine|widen",
        )),
    ),
    link(english(BLINK), near(SIGHT)),
    link(
        owned(),
        earlier(noun("tear|eyelid|eyelash|lens|eyedrop|blindfold|iris")),
    ),
    link(owned(), earlier(noun("drop"))).also(near(SIGHT)),
    link(
        owned(),
        later(verb(
            "dilate|blink|squint|water|glow|sparkle|widen|focus|fill",
        )),
    )
    .also(near(SIGHT)),
    link(
        predicate(verb("fill|brim|well|stream|sting|glisten|shine|blur|water")),
        later(noun("tear|sunlight|smoke|glare")),
    ),
    link(
        english(verb("close|shut|rub|open|keep")),
        near(noun(
            "sleep|dream|sleepiness|nap|bed|yawn|exhaustion|pillow",
        )),
    )
    .also(owned()),
    link(owned(), earlier(verb("blink|squint|dilate"))),
    link(
        english(verb("close|shut|keep")),
        next(word("shut|closed|open|tightly")),
    )
    .also(later(verb(
        "see|look|sleep|rest|imagine|visualize|relax|pray",
    ))),
];

const FLY: Slot = verb("fly|take|land|depart|approach|circle|crash|taxi|touch|soar|descend|climb|disappear|glide|bank|board|leave|arrive|carry|lift|divert|turn|reach");
const AIR: Slot = noun("runway|airstrip|terminal|pilot|flight|airline|sky|airport|airfield|wing|passenger|gate|air|cloud|altitude|takeoff|landing|cockpit|turbulence|luggage|baggage|tarmac|hangar|airplane|engine");
pub(super) const PLANE: &[Link] = &[
    link(prev(word("jet|propeller|cargo|passenger|fighter|transport|twin-engine|single-engine|private|chartered|model|commercial|seaplane|military|supersonic|training|airmail|rescue|reconnaissance")), earlier(FLY)),
    link(prev(word("jet|propeller|cargo|passenger|fighter|twin-engine|single-engine|chartered|commercial|supersonic")), near(AIR)),
    link(predicate(FLY), near(AIR)),
    link(predicate(verb("take|touch|lift")), later(word("off|down"))).also(prev(DET)),
    link(
        english(verb("board|catch|miss|pilot|fly|land|charter")),
        near(AIR),
    ),
    link(
        english(verb("board|catch|miss|pilot|fly|land|charter")),
        later(word("to|from|before|after|bound|headed|departing")),
    ),
    link(
        // An airport may border a plain. Locative "on/by/onto" on its
        // own cannot establish that a passenger has boarded anything.
        english(word("aboard")),
        near(noun(
            "airport|boarding|flight|pilot|airline|runway|luggage|baggage|seat|passenger",
        )),
    ),
    link(
        next(noun("ticket")),
        earlier(verb(
            "book|buy|reserve|purchase|pay|print|cancel|change|sell",
        )),
    ),
];

const DRIVER: Slot = noun("driver|cyclist|motorist|conductor|passenger|bus|train|truck|car|taxi|van|vehicle|bicycle|bike|motorcycle|tram|subway|coach|trolley|streetcar|transit|traffic|crossing|intersection|brake|wheel|road|railway|station|route|engine");
const STOP: Slot = word("complete|full|sudden|abrupt|quick|gentle|smooth|gradual|emergency|slow|screeching|grinding|shuddering|skidding|rolling|dead");
pub(super) const HALT: &[Link] = &[
    link(
        prev(word("next|first|last|final|previous|nearest")),
        complement(
            "on|along|before|after",
            noun("route|line|tram|subway|train|bus|schedule|journey|ride|station|loop|railway"),
        ),
    )
    .also(near(DRIVER)),
    link(
        prev(STOP),
        earlier(verb(
            "come|bring|roll|pull|grind|slide|screech|skid|slow|glide|coast|ease|make",
        )),
    )
    .also(near(DRIVER)),
    link(
        prev(word("bus|tram|train|subway|trolley|streetcar")),
        earlier(verb(
            "wait|stand|walk|run|get|meet|drop|reach|arrive|pass|leave|catch|miss|approach|find",
        )),
    ),
    link(
        prev(word(
            "next|last|first|final|nearest|previous|scheduled|request|express",
        )),
        near(DRIVER),
    )
    .also(near(verb(
        "get|alight|miss|announce|request|arrive|leave|board|reach|wait|make|call|change",
    ))),
    link(
        english(verb("request|signal|announce|miss|approach|make")),
        near(noun(
            "bus|train|tram|conductor|passenger|route|station|driver|cord|bell",
        )),
    ),
    link(next(noun("sign")), earlier(verb("run|ignore|obey"))),
];

const DEEP: Slot = word("deep|long|slow|quick|short|sharp|shallow|steady|ragged|last|final|single|labored|laboured|heavy");
const AIRWAY: Slot = noun("diver|swimmer|freediver|snorkeler|lung|air|underwater|surface|nose|mouth|nostril|breathing|inhalation|exhalation|sigh");
const BREATHE: Slot = verb("exhale|inhale|breathe|dive|plunge|surface|blow|sigh|gasp|speak|answer|sing|whistle|cough|pant|submerge|swim");
pub(super) const BREATH: &[Link] = &[
    link(
        owned(),
        complement(
            "under|beneath",
            noun("water|surface|wave|pool|ice|sea|ocean"),
        ),
    )
    .also(earlier(verb("hold|catch|draw|take"))),
    link(prev(DEEP), earlier(verb("take|draw|hold"))).also(later(word(
        "underwater|lungs|nostrils|exhaling|inhaling|breathing|seconds",
    ))),
    link(
        prev(DEEP),
        earlier(verb("take|draw|inhale|release|exhale|catch|hold|let")),
    )
    .also(near(AIRWAY)),
    link(prev(DEEP), near(verb("inhale|exhale|release|catch|hold"))),
    link(prev(DEEP), earlier(verb("take|draw|hold"))).also(later(BREATHE)),
    link(
        english(verb("hold|catch|regain|recover|save|lose|waste")),
        owned(),
    )
    .also(near(AIRWAY)),
    link(english(verb("hold|catch|regain|recover")), owned()).also(later(word(
        "underwater|seconds|minute|minutes|surface|again|after|before",
    ))),
    link(english(verb("catch|regain|recover")), owned()).also(earlier(verb(
        "run|climb|pause|stop|struggle|pant|race|sprint|gasp|wait|rest",
    ))),
];

const SEATING: Slot = word("aisle|window|passenger|driver|front|back|rear|middle|reserved|assigned|vacant|empty|available|upright|ejector|booster|child|folding|numbered|extra");
const SITTING: Slot = verb("take|book|reserve|find|choose|select|assign|offer|vacate|claim|switch|change|give|return|occupy|move|leave|locate|exchange|get|upgrade|prefer|adjust|recline|fold");
const ROW: Slot = noun("row|aisle|window|train|theater|theatre|plane|airplane|passenger|flight|usher|bus|driver|stadium|ticket|boarding|gate|auditorium|cinema|balcony|seatbelt|armrest|cabin|landing|takeoff");
pub(super) const SEAT: &[Link] = &[
    link(owned(), earlier(verb("give|offer|yield|vacate|surrender|save|reserve|keep|assign|switch|swap|recline|adjust|exchange|change|choose|select|find|return|occupy|locate"))).also(complement("on|in|aboard|near|by", ROW)),
    link(owned(), earlier(verb("give|offer|yield|vacate|surrender|swap|save|reserve"))).also(later(noun("passenger|row|aisle|window|flight|train|bus|usher|ticket|tram|subway"))),
    link(english(verb("book|reserve|choose|select|assign|occupy|vacate|change|switch|swap|find|recline")), complement("in|on|near|by|beside|at", noun("row|aisle|window|theatre|theater|flight|bus|train|cabin|cinema|stadium|balcony|auditorium"))),
    link(prev(SEATING), earlier(SITTING)).also(near(ROW)),
    link(
        prev(word("window|aisle|booster|passenger|reserved|assigned")),
        earlier(verb(
            "book|take|reserve|choose|assign|prefer|request|offer|select|switch|vacate|recline",
        )),
    ),
    link(english(SITTING), later(noun("row|armrest|seatbelt|aisle"))).also(near(noun(
        "ticket|row|aisle|window|flight|train|plane|bus|theater|theatre|usher",
    ))),
    link(
        english(verb(
            "return|adjust|bring|move|raise|place|put|keep|restore",
        )),
        later(word("upright")),
    )
    .also(later(noun("position|landing|takeoff"))),
    link(
        next(noun("belt")),
        earlier(verb(
            "fasten|buckle|unfasten|wear|adjust|tighten|release|unbuckle|undo",
        )),
    ),
    link(english(verb("recline|vacate")), owned()),
];

const INK: Slot = noun("ink|page|inkwell|cartridge|nib|refill|stationery|notebook|paper|signature|pencil|cap|reservoir|handwriting");
const PEN_KIND: Slot = word("ballpoint|ball-point|fountain|rollerball|felt-tip|gel|marker|ink|refillable|calligraphy|writing|quill|fine-point");
const WRITE: Slot = verb("write|scribble|sign|sketch|draw|jot|underline|fill|complete|initial|mark|doodle|lend|borrow|refill|uncap|cap");
pub(super) const PEN: &[Link] = &[
    link(prev(PEN_KIND), near(INK)),
    link(prev(PEN_KIND), near(WRITE)),
    link(prev(PEN_KIND), earlier(verb("take|use|pick|hold|carry|buy|remove|pull|open|lose|keep|give"))),
    link(english(word("with|using")), earlier(WRITE)).also(near(noun("ink|signature|inkwell|notebook|contract|letter|form|receipt|cheque|application|note|agreement|page|document"))),
    link(english(verb("borrow|lend|hand|take|use|pass|grab|find|need|carry|pick")), near(INK)).also(near(WRITE)),
    link(english(verb("refill|fill|dip|replace|cap|uncap")), later(noun("ink|inkwell|cartridge"))),
    link(predicate(verb("run|write|leak|drip")), later(noun("ink"))),
    link(next(word("to")), later(verb("sign|jot|scribble|write|sketch|draw|underline|initial|mark"))).also(earlier(verb("use|borrow|lend|grab|take|need|reach|pick|find|carry"))),
];

const BRAKE_KIND: Slot = word("front|rear|disc|disk|drum|emergency|parking|hydraulic|air|pneumatic|antilock|anti-lock|electric|wheel|worn|faulty|defective|squeaky|new");
const GARAGE: Slot = noun("mechanic|driver|cyclist|pad|rotor|pedal|fluid|wheel|tire|tyre|car|truck|van|bicycle|bike|vehicle|bus|motorcycle|engine|traffic|collision|road|hill|intersection|crossing|steering|garage|motorist|brake");
const SERVICE_VERB: Slot = verb("engage|apply|hit|press|pump|slam|step|stamp|check|inspect|replace|fix|repair|test|release|squeeze|adjust|bleed|service|tighten|install|use|disable|pull|tap|jam|ease");
pub(super) const BRAKES: &[Link] = &[
    link(
        english(word("on|off")),
        earlier(verb("slam|stomp|stamp|step|jam|tap|ease")),
    )
    .also(later(verb(
        "stop|skid|avoid|swerve|slow|prevent|crash|miss|block",
    ))),
    link(prev(BRAKE_KIND), near(GARAGE)),
    link(prev(BRAKE_KIND), earlier(SERVICE_VERB)),
    link(english(SERVICE_VERB), near(GARAGE)),
    link(
        english(word("on|off")),
        earlier(verb("slam|stamp|step|stand|stomp|tap|hit|ease|jam")),
    )
    .also(near(GARAGE)),
    link(
        predicate(verb(
            "fail|squeal|screech|lock|overheat|stick|malfunction|squeak|wear|grind",
        )),
        near(GARAGE),
    ),
    link(
        english(verb("apply|engage|hit|slam|pump|release|squeeze")),
        later(verb("stop|slow|avoid|skid|prevent|crash|swerve")),
    ),
    link(
        english(word("on|of|in")),
        earlier(noun("pad|fluid|rotor|disc|disk|wheel")),
    )
    .also(earlier(SERVICE_VERB)),
];

const FORECAST: Slot = noun("forecast|forecaster|condition|report|map|station|radar|balloon|satellite|prediction|warning|advisory|pattern|update|service|channel|alert|data|vane");
const CLIMATE: Slot = word("bad|good|fair|fine|cold|warm|hot|rainy|wet|dry|nice|lovely|beautiful|sunny|stormy|windy|clear|extreme|severe|harsh|foul|rough|poor|perfect|terrible|inclement|adverse|mild|freezing|unpredictable|unusual|unsettled|dangerous|winter|summer|local|daily|weekly|evening|morning|latest|current|national|regional|marine");
const SKY: Slot = noun("rain|snow|sunshine|storm|sun|wind|thunderstorm|fog|temperature|cloud|shower|flood|climate|tornado|ice|hurricane|rainfall|snowfall|holiday|picnic|flight|weekend");
pub(super) const WEATHER: &[Link] = &[
    // Causal prepositions require an attributive modifying the target;
    // don't interpret a clause after "clear/local whether" as a noun.
    link(prev(word("severe|bad|inclement|extreme|harsh|unpredictable|windy|stormy|rainy|foggy|dangerous|adverse|terrible|foul|freezing|icy|wet|snowy")), english(word("of|despite|during|in|under|by|through"))),
    link(next(FORECAST), prev(CLIMATE)),
    link(next(FORECAST), prev(word("today's|today’s|tomorrow's|tomorrow’s|yesterday's|yesterday’s|tonight's|tonight’s|hourly|extended|official|updated|long-range|seven-day|public|reliable"))),
    link(next(FORECAST), earlier(verb("check|read|watch|obtain|issue|hear|consult|update|broadcast|listen"))).also(later(SKY)),
    link(prev(word("severe|sunny|inclement|adverse|bad|extreme|stormy|rainy|harsh|cold|wet|windy|freezing|unpredictable")), near(SKY)),
    link(prev(word("sunny|rainy|stormy|cloudy|cold|warm|hot|nice|good|beautiful|bad|extreme|severe|inclement|unpredictable")), earlier(verb("enjoy|expect|predict|cancel|postpone|delay|experience|cause|blame|forecast|report"))),
    link(prev(word("severe|inclement|adverse|bad|extreme|stormy|harsh|winter|unpredictable")), predicate(verb("delay|cause|cancel|force|prevent|disrupt|hamper|ruin|postpone"))),
    link(prev(word("the")), predicate(verb("improve|clear|worsen|deteriorate|turn|stay|remain|permit|affect|hold|warm"))),
    link(prev(word("the")), near(SKY)).also(later(word("sunny|rainy|windy|cold|warm|hot|bad|good|nice|clear|fine|better|worse|mild|wet|dry|perfect|beautiful|forecast|cloudy"))),
];
