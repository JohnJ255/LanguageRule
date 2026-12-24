//! Loopback probe for the full service. Never load a second copy of the
//! dictionaries in a memory-limited container or follow a redirect.
use serde_json::Value;
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpStream},
    time::Duration,
};

fn invalid() -> io::Error {
    io::Error::other("local proofreading service not ready")
}

fn request(port: u16, path: &str, body: &str) -> io::Result<Value> {
    let timeout = Duration::from_secs(5);
    let mut stream = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), timeout)?;
    stream.set_read_timeout(Some(timeout))?;
    stream.set_write_timeout(Some(timeout))?;
    // Our own tiny_http answers HTTP/1.0 without chunked transfer coding.
    let method = if body.is_empty() { "GET" } else { "POST" };
    write!(stream,
        "{method} {path} HTTP/1.0\r\nConnection: close\r\nContent-Type: application/x-www-form-urlencoded\r\nContent-Length: {}\r\n\r\n{body}",
        body.len())?;
    let mut response = String::new();
    stream.take(65536).read_to_string(&mut response)?;
    let (headers, data) = response.split_once("\r\n\r\n").ok_or_else(invalid)?;
    if !headers.starts_with("HTTP/1.0 200 ") {
        return Err(invalid());
    }
    serde_json::from_str(data).map_err(|_| invalid())
}

pub(super) fn ready() -> io::Result<()> {
    let languages = request(8010, "/v2/languages", "")?;
    let packs = languages
        .as_array()
        .filter(|v| !v.is_empty())
        .ok_or_else(invalid)?;
    for pack in packs {
        let code = pack["code"].as_str().ok_or_else(invalid)?;
        let locale = pack["longCode"].as_str().ok_or_else(invalid)?;
        let query = form_urlencoded::Serializer::new(String::new())
            .append_pair("language", code)
            .append_pair("word", "probe")
            .finish();
        if !request(8011, &format!("/analyze?{query}"), "")?["readings"].is_array() {
            return Err(invalid());
        }
        let body = form_urlencoded::Serializer::new(String::new())
            .append_pair("language", locale)
            .append_pair("text", "Probe.")
            .finish();
        if !request(8010, "/v2/check", &body)?["matches"].is_array() {
            return Err(invalid());
        }
    }
    Ok(())
}
