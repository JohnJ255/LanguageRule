use languagerule::{valid_word, CheckLevel, Language, Packs, WordChoice, YoPolicy};
use serde_json::{json, Value};
use std::{collections::HashMap, env, io, path::Path};
use std::{collections::HashSet, sync::Arc, thread};
use tiny_http::{Header, Method, Request, Response, Server};

mod healthcheck;

fn respond(request: Request, status: u16, value: Value) {
    let body = Response::from_string(value.to_string())
        .with_status_code(status)
        .with_header(Header::from_bytes("Content-Type", "application/json; charset=utf-8").unwrap())
        .with_header(Header::from_bytes("Cache-Control", "no-store").unwrap());
    let _ = request.respond(body);
}

// Form decoding normally replaces invalid UTF-8. Never issue offsets
// against a silently repaired copy, or let a later field overwrite text.
fn params(data: &[u8], allowed: &[&str]) -> Result<HashMap<String, String>, u16> {
    for (i, b) in data.iter().enumerate() {
        if *b == b'%'
            && !(data.get(i + 1).is_some_and(u8::is_ascii_hexdigit)
                && data.get(i + 2).is_some_and(u8::is_ascii_hexdigit))
        {
            return Err(400);
        }
    }
    let mut args = HashMap::new();
    for (name, value) in form_urlencoded::parse(data) {
        if !allowed.contains(&name.as_ref()) || args.contains_key(name.as_ref()) {
            return Err(400);
        }
        // U+FFFD itself is valid input. Verify the original bytes only
        // when lossy decoding might actually have replaced a character.
        if value.contains('\u{fffd}')
            && percent_encoding::percent_decode(data)
                .decode_utf8()
                .is_err()
        {
            return Err(400);
        }
        args.insert(name.into_owned(), value.into_owned());
    }
    Ok(args)
}

fn personal_words(raw: Option<&str>) -> Result<HashSet<String>, u16> {
    let mut words = HashSet::new();
    if let Some(raw) = raw.filter(|s| !s.is_empty()) {
        for (i, word) in raw.split(',').enumerate() {
            if i >= 256 || !valid_word(word) {
                return Err(400);
            }
            words.insert(word.to_owned());
        }
    }
    Ok(words)
}

fn morphology(request: &Request, packs: &Packs) -> Result<Value, u16> {
    if request.method() != &Method::Get {
        return Err(405);
    }
    let (path, raw) = request.url().split_once('?').unwrap_or((request.url(), ""));
    if !matches!(path, "/forms" | "/analyze") {
        return Err(404);
    }
    if raw.len() > 4096 {
        return Err(400);
    }
    let args = params(raw.as_bytes(), &["language", "word"])?;
    let word = args.get("word").filter(|s| valid_word(s)).ok_or(400u16)?;
    let lexicon = &args
        .get("language")
        .and_then(|code| packs.by_code(code))
        .ok_or(400u16)?
        .lexicon;
    match path {
        "/forms" => Ok(json!(lexicon.forms(word))),
        "/analyze" => Ok(json!({"readings":lexicon.analyze(word)})),
        _ => Err(404),
    }
}

fn server(host: &str, port: u16) -> io::Result<Server> {
    Server::http((host, port)).map_err(io::Error::other)
}

fn coverage(packs: &Packs) -> Value {
    let mut result = json!({"parity":false});
    for (code, pack) in packs.iter() {
        if let Some(engine) = &pack.checker {
            result[code] = json!(engine.grammar.coverage);
            result[code]["context_rules"] = json!(pack.lexicon.context_rules().len());
        }
    }
    result
}

fn check(request: &mut Request, packs: &Packs, partial: bool) -> Result<Value, u16> {
    if request.method() == &Method::Get {
        return match request.url() {
            "/v2/check" => Err(405),
            "/v2/languages" => Ok(Value::Array(
                packs
                    .iter()
                    .map(|(code, p)| json!({"code":code,"longCode":p.locale}))
                    .collect(),
            )),
            "/coverage" => Ok(coverage(packs)),
            _ => Err(404),
        };
    }
    if matches!(request.url(), "/coverage" | "/v2/languages") {
        return Err(405);
    }
    if request.url() != "/v2/check" {
        return Err(404);
    }
    if request.method() != &Method::Post {
        return Err(405);
    }
    if !partial {
        return Err(503);
    }
    let size = request.body_length().ok_or(411u16)?;
    if size > 256 * 1024 {
        return Err(413);
    }
    let mut body = vec![0; size];
    request
        .as_reader()
        .read_exact(&mut body)
        .map_err(|_| 400u16)?;
    let args = params(
        &body,
        &[
            "language",
            "text",
            "disabledRules",
            "enabledOnly",
            "level",
            "wordChoice",
            "yo",
            "personalWords",
        ],
    )?;
    if args.get("enabledOnly").is_some_and(|s| s != "false") {
        return Err(400);
    }
    let disabled: HashSet<&str> = args
        .get("disabledRules")
        .map(|s| s.split(',').collect())
        .unwrap_or_default();
    let checker = args
        .get("language")
        .and_then(|locale| packs.by_locale(locale))
        .and_then(|p| p.checker.as_ref())
        .ok_or(400u16)?;
    let level = match args.get("level").map(String::as_str) {
        None | Some("default") => CheckLevel::Default,
        Some("picky") => CheckLevel::Picky,
        _ => return Err(400),
    };
    let choice = match args.get("wordChoice").map(String::as_str) {
        None | Some("off") => WordChoice::Off,
        Some("strict") if checker.lexicon.lang != Language::Text => WordChoice::Strict,
        _ => return Err(400),
    };
    let yo = match args.get("yo").map(String::as_str) {
        None => YoPolicy::Optional,
        Some("optional") if checker.lexicon.lang == Language::Russian => YoPolicy::Optional,
        Some("consistent") if checker.lexicon.lang == Language::Russian => YoPolicy::Consistent,
        _ => return Err(400),
    };
    let text = args.get("text").ok_or(400u16)?;
    if text.encode_utf16().count() > 20000 {
        return Err(413);
    }
    let personal = personal_words(args.get("personalWords").map(String::as_str))?;
    let matches = checker
        .check_with_word_choice(text, &disabled, &personal, yo, level, choice)
        .map_err(|_| 503u16)?;
    Ok(json!({"matches":matches,"experimental":true,"parity":false}))
}

fn main() -> io::Result<()> {
    if env::args().any(|a| a == "--healthcheck") {
        return healthcheck::ready();
    }
    let root = env::var("PROOF_DATA").unwrap_or_else(|_| "/data".into());
    let host = env::var("PROOF_BIND").unwrap_or_else(|_| "127.0.0.1".into());
    let only_morphology = env::args().any(|a| a == "--morphology-only");
    let root = Path::new(&root);
    let directory = env::var_os("PROOF_PACKS")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| root.join("languages"));
    let selection = env::var("PROOF_LANGUAGES").ok();
    let packs = Arc::new(Packs::load(
        root,
        &directory,
        selection.as_deref(),
        only_morphology,
    )?);
    if !only_morphology {
        for (code, pack) in packs.iter() {
            let engine = pack.checker.as_ref().unwrap();
            let c = &engine.grammar.coverage;
            eprintln!(
                "{}: XML compiled {}/{}, off {}, rejected {:?}; partial, no parity",
                code, c.compiled, c.total, c.off, c.unsupported
            );
        }
        if env::args().any(|a| a == "--coverage") {
            println!("{}", coverage(&packs));
            return Ok(());
        }
        let partial = env::var("EXPERIMENTAL_PARTIAL_CHECK").as_deref() == Ok("1");
        let http = server(&host, 8010)?;
        let packs = packs.clone();
        thread::spawn(move || {
            for mut req in http.incoming_requests() {
                match check(&mut req, &packs, partial) {
                    Ok(body) => respond(req, 200, body),
                    Err(status) => respond(
                        req,
                        status,
                        json!({"error":"experimental check unavailable or invalid request"}),
                    ),
                }
            }
        });
    }
    let service = server(&host, 8011)?;
    for req in service.incoming_requests() {
        match morphology(&req, &packs) {
            Ok(body) => respond(req, 200, body),
            Err(status) => respond(req, status, json!({})),
        }
    }
    Err(io::Error::other("listener ended"))
}
