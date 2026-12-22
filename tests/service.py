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
                break
            except OSError:
                if time.monotonic() > deadline:
                    raise
                time.sleep(.2)
        coverage = request(0, "/coverage")
        assert not coverage["parity"]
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
