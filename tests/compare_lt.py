"""Optional differential test of two loopback servers on original synthetic pairs.

Neither server is started by this script. Never send manuscripts or personal
word lists. No proxies, redirects, external hosts, response dumps or network CI.
"""
import argparse
from collections import Counter
from http.client import HTTPConnection
import json
from urllib.parse import urlencode

from prose import MIN_PAIRS, pairs, utf16, verify_distinct


def matches(response, reference):
    if reference:
        info = response["software"]
        if info["name"] != "LanguageTool" or info["version"] != "6.8":
            raise ValueError("expected a LanguageTool 6.8 reference")
        if response.get("warnings", {}).get("incompleteResults"):
            raise ValueError("incomplete reference result")
    elif response.get("experimental") is not True or response.get("parity") is not False:
        raise ValueError("expected the experimental LanguageRule server")
    result = response["matches"]
    if not isinstance(result, list):
        raise ValueError("invalid matches")
    return result


def request(port, lang, text, reference, word_choice=False):
    params = {"language": {"ru": "ru-RU", "en": "en-US"}[lang], "text": text}
    if word_choice and not reference:
        params["wordChoice"] = "strict"
    body = urlencode(params)
    conn = HTTPConnection("127.0.0.1", port, timeout=60)
    try:
        conn.request("POST", "/v2/check", body, {"Content-Type": "application/x-www-form-urlencoded"})
        reply = conn.getresponse()
        if reply.status != 200:
            raise ValueError(f"unexpected HTTP status: {reply.status}")
        return matches(json.load(reply), reference)
    finally:
        conn.close()


def signature(text, hits):
    """Project to ordered fields available from both servers, without sorting or deduplication."""
    source = utf16(text)
    result = []
    for hit in hits:
        offset, length = hit["offset"], hit["length"]
        start, end = 2 * offset, 2 * (offset + length)
        if not 0 <= start <= end <= len(source):
            raise ValueError("invalid UTF-16 span")
        # Check both boundaries, including zero-width insertions.
        source[:start].decode("utf-16-le")
        source[start:end].decode("utf-16-le")
        rule = hit["rule"]
        result.append((rule["id"], offset, length,
                       tuple(item["value"] for item in hit["replacements"]),
                       hit["message"], rule["category"]["id"], rule["category"]["name"]))
    return result


def repair(before, after, start, end, findings):
    """One suggestion must reproduce the whole target sentence."""
    source, target = utf16(before), utf16(after)
    rank = 0
    for _, pos, length, options, *_ in findings:
        if not (pos < end and pos + length > start):
            continue
        for index, option in enumerate(options):
            if source[:2 * pos] + utf16(option) + source[2 * (pos + length):] == target:
                rank = max(rank, 2 if index == 0 else 1)
    return rank


def evaluate_pair(check, row, counts):
    _, lang, prefix, bad, good, suffix = row
    before, after = prefix + bad + suffix, prefix + good + suffix
    start = len(utf16(prefix)) // 2
    end = start + len(utf16(bad)) // 2
    changed = []
    for kind, text in (("error", before), ("control", after)):
        a, b = [signature(text, check(lang, text, ref)) for ref in (True, False)]
        ids = [item[:3] for item in a] == [item[:3] for item in b]
        suggestions = [item[:4] for item in a] == [item[:4] for item in b]
        counts.update(texts=1, same_id_span=ids, same_replacements=suggestions, same_all=a == b,
                      both_empty=not a and not b)
        if kind == "error":
            x, y = (repair(before, after, start, end, items) for items in (a, b))
            counts.update(pairs=1, lt_fixed=x > 0, lr_fixed=y > 0, lt_first=x == 2, lr_first=y == 2,
                          only_lt=x > 0 and not y, only_lr=y > 0 and not x, neither=not x and not y)
        else:
            counts.update(lt_controls_flagged=bool(a), lr_controls_flagged=bool(b))
        if a != b:
            reason = "id/span" if not ids else "alternatives" if not suggestions else "metadata"
            changed.append((kind, reason, [m[0] for m in a], [m[0] for m in b]))
    return changed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--reference-port", type=int, required=True)
    parser.add_argument("--candidate-port", type=int, required=True)
    parser.add_argument("--corpus", choices=(*MIN_PAIRS, "all"), default="frontier")
    parser.add_argument("--details", action="store_true")
    args = parser.parse_args()
    ports = {args.reference_port, args.candidate_port}
    if len(ports) != 2 or not all(1 <= p <= 65535 for p in ports):
        parser.error("use two distinct loopback ports")

    def check(code, text, ref):
        return request(args.reference_port if ref else args.candidate_port, code, text, ref)

    verify_distinct((name, pairs(name)) for name in MIN_PAIRS)
    totals = {"ru": Counter(), "en": Counter()}
    for corpus in MIN_PAIRS if args.corpus == "all" else [args.corpus]:
        by_lang = {"ru": Counter(), "en": Counter()}
        for row in pairs(corpus):
            line, lang = row[:2]
            changes = evaluate_pair(check, row, by_lang[lang])
            if changes and args.details:
                print(corpus, line, lang, json.dumps(changes))
        for code, counts in by_lang.items():
            if counts["pairs"] < MIN_PAIRS[corpus]:
                raise ValueError("incomplete corpus")
            totals[code].update(counts)
            print(corpus, code, json.dumps(counts, sort_keys=True), flush=True)
    if args.corpus == "all":
        for code, counts in totals.items():
            print("all", code, json.dumps(counts, sort_keys=True))


if __name__ == "__main__":
    main()
