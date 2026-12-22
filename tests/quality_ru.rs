//! Independent examples for contextual Russian decisions in the full pack.
use languagerule::Packs;
use std::{collections::HashSet, env, path::Path};

#[test]
fn russian_context_requires_evidence_on_both_sides_of_an_ambiguous_form() {
    let data = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let root = Path::new(&data);
    let packs = Packs::load(root, &root.join("languages"), Some("ru"), false).unwrap();
    let ru = packs.by_code("ru").unwrap().checker.as_ref().unwrap();
    let run =
        |text: &str, disabled: HashSet<&str>| ru.check(text, &disabled, &HashSet::new()).unwrap();
    let whose = "LR_RU_WHOSE_PARTICLE";
    let possessive = "LR_FALLBACK_RU_POSSESSIVE";
    let comma = "LR_RU_CLAUSE_COMMA";
    let direction = "LR_RU_TURN_DIRECTION";
    let certainty = "LR_RU_CERTAINTY";
    let gender = "Unify_Adj_NN_gender";
    let name = "SoglasovanieNN_Verb";
    let negated_be = "LR_RU_NEGATED_BE";
    let postposed = "LR_FALLBACK_RU_PAST_SUBJECT";
    for (id, sentence, marked, fix) in [
        (
            postposed,
            "Вдоль дороги росла высокие сосны.",
            "росла",
            "росли",
        ),
        (
            postposed,
            "Вокруг старой башни тянулся глубокие рвы.",
            "тянулся",
            "тянулись",
        ),
        (
            postposed,
            "Среди кустов виднелся красные цветы.",
            "виднелся",
            "виднелись",
        ),
        (
            postposed,
            "🙂. Напротив школы висел новые флаги.",
            "висел",
            "висели",
        ),
        (
            postposed,
            "Позади сарая стояло старые лодки.",
            "стояло",
            "стояли",
        ),
        (
            postposed,
            "Вдоль берега стояла белые дома.",
            "стояла",
            "стояли",
        ),
        (postposed, "У двери висел старые часы.", "висел", "висели"),
        (
            name,
            "Оля оказался за домом.",
            "Оля оказался",
            "Оля оказалась",
        ),
        (
            name,
            "Лена остановился у моста.",
            "Лена остановился",
            "Лена остановилась",
        ),
        (
            name,
            "Коля спряталась под столом.",
            "Коля спряталась",
            "Коля спрятался",
        ),
        (negated_be, "Они небыли готовы.", "небыли", "не были"),
        (negated_be, "Вы небыли дома?", "небыли", "не были"),
        (negated_be, "Мы небыли в школе.", "небыли", "не были"),
        (negated_be, "Мы небыли согласны с ней.", "небыли", "не были"),
        (
            whose,
            "В снегу видны чьи то мокрые следы.",
            "чьи то",
            "чьи-то",
        ),
        (
            whose,
            "Я поднял чью то старую кожаную сумку.",
            "чью то",
            "чью-то",
        ),
        (
            whose,
            "Чья то красная шапка лежала на полу.",
            "Чья то",
            "Чья-то",
        ),
        (possessive, "Курьер забрал наш письма.", "наш", "наши"),
        (possessive, "Она мыла свой руки.", "свой", "свои"),
        (possessive, "Он забрал мой ключи.", "мой", "мои"),
        (
            comma,
            "Никто не мог понять почему погасли огни.",
            " почему",
            ", почему",
        ),
        (
            comma,
            "Я пытался узнать отчего замолчала птица.",
            " отчего",
            ", отчего",
        ),
        (
            comma,
            "Мы спорили о том как выбрать дорогу.",
            " как",
            ", как",
        ),
        (
            comma,
            "Она спросила о том куда он уехал.",
            " куда",
            ", куда",
        ),
        (
            direction,
            "У развилки поверните на лево.",
            "на лево",
            "налево",
        ),
        (
            direction,
            "Всадник сворачивает на право к лесу.",
            "на право",
            "направо",
        ),
        (certainty, "🙂. — Ты точно уверенна?", "уверенна", "уверена"),
        (certainty, "Вы уверенны?", "уверенны", "уверены"),
        (
            certainty,
            "Она была уверенна, что он дома.",
            "уверенна",
            "уверена",
        ),
        (certainty, "Я уверенна в этом.", "уверенна", "уверена"),
        (
            certainty,
            "Мы уверенны в своих силах.",
            "уверенны",
            "уверены",
        ),
        (
            certainty,
            "Я была уверенна в твоём успехе.",
            "уверенна",
            "уверена",
        ),
        (
            certainty,
            "Она уверенна в нашей победе.",
            "уверенна",
            "уверена",
        ),
        (certainty, "Я уверенна в его словах.", "уверенна", "уверена"),
        (
            gender,
            "Над старым рекой кружили чайки.",
            "старым рекой",
            "старой рекой",
        ),
        (
            gender,
            "За новым дверью стоял шкаф.",
            "новым дверью",
            "новой дверью",
        ),
        (
            gender,
            "Под красным крышей жил художник.",
            "красным крышей",
            "красной крышей",
        ),
        (
            name,
            "Таня хотел закрыть окно.",
            "Таня хотел",
            "Таня хотела",
        ),
        (
            name,
            "🙂. — Илья пыталась найти ключ.",
            "Илья пыталась",
            "Илья пытался",
        ),
        (name, "Коля купила хлеб.", "Коля купила", "Коля купил"),
        (
            comma,
            "Врач не мог сказать что попало в глаз.",
            " что",
            ", что",
        ),
        (
            comma,
            "Кто мог знать куда попало письмо?",
            " куда",
            ", куда",
        ),
        (
            "NO_KAK_POPALO",
            "Он мог ответить, что попало.",
            ", что попало",
            " что попало",
        ),
        (
            "NO_KAK_POPALO",
            "Он бросил вещи, где попало.",
            ", где попало",
            " где попало",
        ),
        (
            gender,
            "Над тихим рекой плыл туман.",
            "тихим рекой",
            "тихой рекой",
        ),
        (
            gender,
            "Перед широким дверью стояла скамейка.",
            "широким дверью",
            "широкой дверью",
        ),
    ] {
        let (prefix, suffix) = sentence.split_once(marked).unwrap();
        let hits = run(sentence, HashSet::new());
        let hit = hits
            .iter()
            .find(|m| m.rule.id == id)
            .unwrap_or_else(|| panic!("{sentence}: {hits:?}"));
        assert_eq!(
            (hit.offset, hit.length),
            (prefix.encode_utf16().count(), marked.encode_utf16().count()),
            "{sentence}"
        );
        assert_eq!(
            hit.replacements.first().map(|r| r.value.as_str()),
            Some(fix),
            "{hits:?}"
        );
        let corrected = format!("{prefix}{fix}{suffix}");
        let remaining = run(&corrected, HashSet::new());
        assert!(remaining.is_empty(), "{corrected}: {remaining:?}");
        assert!(
            run(sentence, HashSet::from([id]))
                .iter()
                .all(|m| m.rule.id != id),
            "{sentence}"
        );
    }

    for (id, text) in [
        (postposed, "Вдоль улицы стоял ряд высоких деревьев."),
        (postposed, "Вдоль тропы стояло два столба."),
        (postposed, "Вдоль дороги посадил молодые деревья."),
        (postposed, "Вокруг дома расставил новые скамейки."),
        (postposed, "Вдоль реки шли целый день."),
        (postposed, "У дома дежурил долгие часы."),
        (postposed, "За воротами ждали один час."),
        (postposed, "Вокруг озера бродил целые сутки."),
        (postposed, "Среди деревьев стоял один дом."),
        (postposed, "Впереди стоял дом, за ним росли ели."),
        (postposed, "Вокруг дома стояли скамейки и столы."),
        // Mismatched modifier or complement: not enough evidence
        // for a verb correction.
        (postposed, "Вдоль берега росла высокие сосна."),
        (postposed, "Вдоль дом стоял высокие деревья."),
        (name, "Женя остановился у дома."),
        (name, "Женя остановилась у дома."),
        (name, "Саша спряталась за дверью."),
        (negated_be, "Мы небыли читали до ночи."),
        (negated_be, "Они небыли дома читали."),
        (negated_be, "Эти небыли знакомы каждому."),
        (negated_be, "Небыли и были слышали все."),
        (negated_be, "Мы слушали старые небыли."),
        (negated_be, "О небыли спорили до утра."),
        (whose, "Чьё то старое пальто?"),
        (whose, "Чьи то были слова?"),
        (whose, "У двери стояли чьи-то грязные сапоги."),
        // Both number and case must also agree across the modifier.
        (whose, "Чья то мокрые шапка."),
        (whose, "Я увидел чью то старая сумку."),
        (possessive, "Повар забрал свой нож."),
        (possessive, "Курьер забрал наши письма."),
        (possessive, "Мастер забрал своих помощников."),
        (possessive, "У забрал свой цвет."),
        (comma, "Мне хотелось узнать когда именно."),
        (comma, "Кто мог знать что угодно о деле?"),
        (comma, "Мы долго спорили о том и об этом."),
        (comma, "Новый том как раз поступил в продажу."),
        (comma, "Он вспомнил о том, как вернулся домой."),
        (comma, "Он мог сказать что попало со злости."),
        (comma, "Ребята старались не спрашивать что попало."),
        (comma, "Она могла сказать что попало и уйти."),
        (direction, "Она претендует на право голоса."),
        (direction, "Они рассчитывали на право выбора."),
        (direction, "На право жить в доме никто не претендовал."),
        (certainty, "Её походка уверенна."),
        (certainty, "Она спокойна и уверенна."),
        (certainty, "Она была уверенна в движениях."),
        (certainty, "Ты уверенна и решительна?"),
        (certainty, "Она держалась уверенно."),
        (certainty, "Она была уверенна в своих движениях."),
        (certainty, "Она была уверенна в этом танце."),
        (name, "Саша пытался закрыть окно."),
        (name, "Саша пыталась закрыть окно."),
        (name, "Женя купила хлеб."),
        (name, "Аню попросил помочь сосед."),
        // An ambiguous accusative is not sufficient: require a given
        // name. Unmodified XML independently warns for some professions
        // when there is no such ambiguity ("Гид хотела показать музей").
        (name, "Гид хотела показать здание."),
        (name, "Врач хотела показать снимок."),
        (name, "Дима и Настя пытались открыть дверь."),
        (gender, "Под старым дубом лежали жёлуди."),
        (gender, "За красной крышей показалась луна."),
        (gender, "Между старым и новым нет разницы."),
        (gender, "Над тихою рекой плыл туман."),
        (gender, "За широкой дверью никого нет."),
    ] {
        let hits = run(text, HashSet::new());
        assert!(hits.iter().all(|m| m.rule.id != id), "{text}: {hits:?}");
    }
}
