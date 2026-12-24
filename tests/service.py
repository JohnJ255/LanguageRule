"""Local HTTP contract and error paths without external endpoints or credentials."""
import concurrent.futures
import json
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path
from xml.etree import ElementTree


def docker(*args):
    return subprocess.check_output(["docker", *args], timeout=30, text=True).strip()


def test(partial, independent=False):
    image = "proof-independent" if independent else "proof-local:6.8"
    cid = docker("run", "-d", "--rm", "--pull=never", "--read-only", "--cpus=.6",
                 "--memory=544m", "--memory-swap=768m", "-p", "127.0.0.1::8010",
                 "-p", "127.0.0.1::8011", "-e", "PROOF_BIND=0.0.0.0",
                 "-e", f"EXPERIMENTAL_PARTIAL_CHECK={int(partial)}", image)
    try:
        urls = ["http://" + docker("port", cid, str(p)) for p in (8010, 8011)]

        def request(port, path, expected=200, data=None):
            try:
                body = data
                if data is not None and not isinstance(data, bytes):
                    body = urllib.parse.urlencode(data).encode()
                with urllib.request.build_opener(urllib.request.ProxyHandler({})).open(
                        urls[port] + path, data=body, timeout=15) as stream:
                    assert stream.status == expected
                    assert stream.headers.get("Cache-Control") == "no-store"
                    return json.load(stream)
            except urllib.error.HTTPError as error:
                assert error.code == expected, (path, error.code, expected)
                assert error.headers.get("Cache-Control") == "no-store"

        deadline = time.monotonic() + 60
        while True:
            try:
                languages = request(0, "/v2/languages")
                # The HTTP listener starts before the separate morphology
                # listener. Wait for both, not just the first socket.
                query = "language=xx&word=lumo" if independent else "language=en&word=book"
                assert request(1, "/analyze?" + query)["readings"]
                break
            except OSError:
                if time.monotonic() > deadline:
                    raise
                time.sleep(.2)
        coverage = request(0, "/coverage")
        assert not coverage["parity"]
        probe = subprocess.run(["docker", "exec", cid, "languagerule", "--healthcheck"],
                               capture_output=True, timeout=30)
        assert (probe.returncode == 0) == partial, (probe.returncode, probe.stderr)
        if not partial:
            assert b"not ready" in probe.stderr
        if partial:
            for language in languages:
                code = language["code"]
                if independent:
                    expected = 0
                else:
                    source = Path(__file__).resolve().parents[1] / "languages" / code / "disambiguation.xml"
                    expected = len(ElementTree.parse(source).findall(".//rule"))
                    assert expected > 0
                assert coverage[code]["context_rules"] == expected, coverage
        if partial:
            locale = languages[0]["longCode"]
            prefix = b"language=" + locale.encode() + b"&text="
            for bad in [b"first&te%78t=last", b"%FE", b"%C3%28", b"\xff",
                        b"%a", b"%g1", b"ok&personalWords=a&personalWords=b"]:
                request(0, "/v2/check", 400, prefix + bad)
            for invalid in ["a, b", "a,,b", "a,", "one.two", "x" * 129, "a," * 256 + "b"]:
                request(0, "/v2/check", 400, {"language": locale, "text": "Ok.",
                                                "personalWords": invalid})
            request(0, "/v2/check", data=prefix + b"100%25+%EF%BF%BD")
            request(1, "/forms?language=en&word=a&word=b", 400)
            request(1, "/missing", 404)
        if independent:
            assert languages == [{"code": "xx", "longCode": "xx-XX"}]
            assert request(1, "/forms?language=xx&word=lumo")["forms"] == ["lumoi"]
            request(0, "/v2/check", 400, {"language": "ru-RU", "text": "Тест."})
            data = {"language": "xx-XX", "text": "🙂 dai lumo."}
            request(0, "/v2/check", 400, {**data, "wordChoice": "strict"})
            result = request(0, "/v2/check", data=data)
            assert result["matches"] == [{
                "offset": 7, "length": 4, "message": "Plural: “lumoi”.",
                "rule": {"id": "XX_NUMBER", "category": {"id": "GRAMMAR", "name": "Agreement"}},
                "replacements": [{"value": "lumoi"}],
            }], result
            assert not request(0, "/v2/check", data={**data, "text": "dai lumoi."})["matches"]
            assert not request(0, "/v2/check", data={**data, "disabledRules": "XX_NUMBER"})["matches"]
            # Personal spellings never switch off unrelated grammar.
            assert request(0, "/v2/check", data={**data, "personalWords": "lumo"}) == result
            return
        assert {x["longCode"] for x in languages} == {"ru-RU", "en-US"}
        request(1, "/forms?language=en&word=" + "a" * 129, 400)
        request(1, "/analyze?language=xx&word=test", 400)
        request(1, "/forms", 405, {})
        request(0, "/v2/check", 405)
        request(0, "/coverage", 405, {})
        request(0, "/v2/languages", 405, {})
        request(0, "/unknown", 404)
        if not partial:
            request(0, "/v2/check", 503, {"language": "en-US", "text": "A test."})
            return
        request(0, "/v2/check", 413, {"language": "en-US", "text": "🙂" * 10001})
        request(0, "/v2/check", 400, {"language": "en-US", "text": "Hi", "enabledOnly": "true"})
        request(0, "/v2/check", 400, {"language": "en-US", "text": "Hi", "level": "unknown"})
        request(0, "/v2/check", 400, {"language": "en-US", "text": "Hi", "wordChoice": "all"})
        for code, locale, before, word, after, target in [
            ("RU", "ru-RU", "🙂 Она сварила куриный ", "сук", " на ужин.", "суп"),
            ("EN", "en-US", "🙂 I ate a slice of ", "breed", " for lunch.", "bread"),
        ]:
            rule = f"LR_{code}_WORD_CHOICE"
            def hints(**opts):
                data = {"language": locale, "text": before + word + after, **opts}
                return [m for m in request(0, "/v2/check", data=data)["matches"]
                        if m["rule"]["category"]["id"] == "WORD_CHOICE"]
            assert not hints() and not hints(level="picky") and not hints(wordChoice="off")
            assert not hints(wordChoice="strict", personalWords=word)
            assert not hints(wordChoice="strict", disabledRules=rule)
            assert not hints(wordChoice="strict", text=before+word.title()+after)
            assert not hints(wordChoice="strict", text=before+"\n"+word+after)
            match, = hints(wordChoice="strict")
            assert match["rule"]["id"] == rule and target in match["message"]
            assert (match["offset"], match["length"]) == (len(before.encode("utf-16-le"))//2, len(word))
            assert match["replacements"] == [{"value": target}]
            assert not hints()
            negatives = {
                "RU": ["Малыш надел тёплую папку на голову, спасаясь от дождя.",
                       "Спросонья широко открыл кот глаза.", "Этот том мне подарил дед."],
                "EN": ["He took a deep bath.", "I turned off the right lamp.",
                       "We need a cup of sea salt.", "This piece talks about art.",
                       "The material is so coarse it is uncomfortable.",
                       "The lining is so coarse you can feel every stitch.",
                       "We are really testing my patients for COVID."],
            }
            for text in negatives[code]:
                assert not hints(wordChoice="strict", text=text), text
            if code == "EN":
                for source, replacement in [("Of coarse you can come with us.", "course"),
                                            ("His jokes tried my limited patients.", "patience")]:
                    hint, = hints(wordChoice="strict", text=source)
                    assert hint["replacements"] == [{"value": replacement}]
        # A masculine inanimate object and a partitive genitive are both
        # grammatical. The intended noun form depends on the entire group.
        for text in ("Это рыбный суп.", "Поешь этого рыбного супа.",
                     "Повар разогрел густой рыбный суп.", "Повар разогрел немного рыбного супа.",
                     "Она заказала тарелку рыбного супа."):
            for choice in ("off", "strict"):
                data = dict(language="ru-RU", text=text, wordChoice=choice)
                assert not request(0, "/v2/check", data=data)["matches"], (text, choice)
        for text, target in [("Повар разогрел густой рыбный сук.", "суп"),
                             ("Она заказала тарелку рыбного сука.", "супа")]:
            data = dict(language="ru-RU", text=text, wordChoice="strict")
            hit, = request(0, "/v2/check", data=data)["matches"]
            assert hit["rule"]["id"] == "LR_RU_WORD_CHOICE", text
            assert hit["replacements"] == [{"value": target}], text
        # The entire development set, including abstentions. One edit, not
        # just an overlapping warning, must reproduce each intended sentence.
        import context_lab
        from compare_lt import repair, signature, utf16
        for code, minimum in [("ru", 16), ("en", 15)]:
            restored = 0
            for a, b, c, d in context_lab.cases(code):
                text, correct = a+b+d, a+c+d
                data = dict(language={"ru": "ru-RU", "en": "en-US"}[code], wordChoice="strict")
                hits = request(0, "/v2/check", data=dict(data, text=text))["matches"]
                restored += repair(text, correct, len(utf16(a))//2, len(utf16(a+b))//2,
                                   signature(text, hits)) == 2
                assert not request(0, "/v2/check", data=dict(data, text=correct))["matches"]
            assert restored >= minimum, (code, restored)
        for text in ["We ate a peace of cake.", "I need to rite a letter."]:
            data = dict(language="en-US", text=text)
            ordinary = request(0, "/v2/check", data=data)
            assert ordinary["matches"] and request(0, "/v2/check", data=dict(
                data, wordChoice="strict")) == ordinary
        for locale, text, optional in [
            ("ru-RU", "Ответ: необычный.", "missing_noun_at_end"),
            ("en-US", "It is 42km away.", "UNIT_SPACE"),
        ]:
            def ids(**params):
                data = {"language": locale, "text": text, **params}
                return {m["rule"]["id"] for m in request(0, "/v2/check", data=data)["matches"]}
            assert optional in ids(level="picky")
            assert optional not in ids(level="default")
            assert optional not in ids()
            assert optional not in ids(level="picky", disabledRules=optional)
        request(0, "/v2/check", 400, {"language": "en-US", "text": "Hi", "yo": "consistent"})
        yo = {"language": "ru-RU", "text": "Вот елка.", "yo": "consistent"}
        assert any(m["rule"]["id"] == "MissingYO" for m in request(0, "/v2/check", data=yo)["matches"])
        assert not any(m["rule"]["id"] == "MissingYO" for m in request(
            0, "/v2/check", data={**yo, "disabledRules": "MissingYO"})["matches"])
        assert request(0, "/v2/check", data={"language": "en-US", "text": "A speling error."})["matches"]

        def personal(i):
            # The same words are checked with and without an allowlist,
            # including requests submitted by two different clients.
            custom = i % 2 == 0
            data = {"language": "en-US", "text": "We visited New Yrok. We will arriving tomorrow."}
            if custom:
                data["personalWords"] = "yrok,Thorn-Vale,O’Linea"
            matches = request(0, "/v2/check", data=data)["matches"]
            ids = {m["rule"]["id"] for m in matches}
            assert "MD_BASEFORM" in ids, ids
            assert ("EN_MULTITOKEN_SPELLING_TWO" in ids) == (not custom), ids
            ru_data = dict(yo, personalWords="елка,Ёжик") if custom else yo
            matches = request(0, "/v2/check", data=ru_data)["matches"]
            assert any(m["rule"]["id"] == "MissingYO" for m in matches) == (not custom)

        with concurrent.futures.ThreadPoolExecutor(2) as pool:
            list(pool.map(personal, range(6)))
        assert request(1, "/analyze?language=en&word=yrok")["readings"] == []
        assert request(1, "/forms?language=en&word=showerheads")["lemma"] == "showerhead"
        surface = urllib.parse.urlencode({"language": "ru", "word": "русско-испанского"})
        assert any(r["lemma"] == "русско-испанский"
                   for r in request(1, "/analyze?" + surface)["readings"])
        assert "русско-испанскими" in request(1, "/forms?" + surface)["forms"]

        def check(i):
            if i % 2:
                assert request(1, "/forms?language=en&word=children")["lemma"] == "child"
                return
            result = request(0, "/v2/check", data={"language": "ru-RU", "text": "🙂 Вот кнгиа.",
                                                 "enabledOnly": "false", "disabledRules": "MissingYO"})
            assert result["experimental"] and not result["parity"]
            assert any(m["offset"] == 7 and m["length"] == 5 and
                       m["rule"]["id"] == "MORFOLOGIK_RULE_RU_RU" for m in result["matches"])
        with concurrent.futures.ThreadPoolExecutor(2) as pool:
            list(pool.map(check, range(12)))
    finally:
        docker("stop", "-t", "3", cid)


if __name__ == "__main__":
    if sys.argv[1:] == ["--independent"]:
        test(True, independent=True)
    elif not sys.argv[1:]:
        test(False)
        test(True)
    else:
        raise SystemExit("usage: python3 -B tests/service.py [--independent]")
    print("HTTP contract passed")
