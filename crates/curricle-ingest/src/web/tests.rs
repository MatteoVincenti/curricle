use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::Mutex;

use super::*;

/// Serve the given responses, one per connection, and remember the request heads.
fn serve(responses: Vec<String>) -> (u16, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = Arc::clone(&seen);
    std::thread::spawn(move || {
        for response in responses {
            let Ok((mut stream, _)) = listener.accept() else { return };
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut head = String::new();
            while reader.read_line(&mut head).is_ok_and(|n| n > 2) {}
            log.lock().unwrap().push(head);
            let _ = stream.write_all(response.as_bytes());
        }
    });
    (port, seen)
}

fn page(headers: &str, body: &str) -> String {
    format!("HTTP/1.1 200 OK\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len())
}

fn redirect(to: &str) -> String {
    format!("HTTP/1.1 302 Found\r\nLocation: {to}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
}

/// `jobs.example` resolves to the local server, every other name to what the test says.
fn client(port: u16, other: &'static [&'static str]) -> Client {
    let lookup = move |host: &str, _: u16| {
        let list: &[&str] = if host == "jobs.example" { &["127.0.0.1"] } else { other };
        Ok(list.iter().map(|a| a.parse().unwrap()).collect())
    };
    Client { lookup: Arc::new(lookup), local_port: Some(port) }
}

fn get(client: &Client, port: u16) -> Result<Fetched, Error> {
    client.fetch(&format!("http://jobs.example:{port}/a"), &Limits::default())
}

const HTML: &str = "Content-Type: text/html; charset=utf-8\r\n";

#[test]
fn follows_redirects_through_the_pinned_address_without_referer_or_cookies() {
    let (port, seen) = serve(vec![redirect("/b"), page(HTML, "hello")]);
    let fetched = get(&client(port, &[]), port).unwrap();
    assert_eq!(fetched.bytes, b"hello");
    assert!(fetched.url.ends_with("/b"));
    let seen = seen.lock().unwrap().join("").to_ascii_lowercase();
    assert!(seen.contains("user-agent: curricle/"));
    assert!(!seen.contains("referer") && !seen.contains("cookie"));
}

#[test]
fn every_hop_is_checked() {
    for target in
        ["http://inside.example/", "http://169.254.169.254/latest", "http://[::1]/", "http://2130706433/"]
    {
        let (port, _) = serve(vec![redirect(target)]);
        let error = get(&client(port, &["10.0.0.1"]), port).unwrap_err();
        assert_eq!(error.code(), "blocked_address", "{target}");
    }
}

#[test]
fn one_private_address_refuses_the_host() {
    let client = client(1, &["93.184.215.14", "127.0.0.1"]);
    let error = client.fetch("http://mixed.example/", &Limits::default()).unwrap_err();
    assert_eq!(error.code(), "blocked_address");
}

#[test]
fn refuses_urls_before_resolving() {
    for (url, code) in [
        ("ftp://jobs.example/", "invalid_url"),
        ("file:///etc/hosts", "invalid_url"),
        ("http://user@jobs.example/", "invalid_url"),
        ("http://jobs.example:8080/", "blocked_address"),
        ("http://127.0.0.1/", "blocked_address"),
        ("http://127.1/", "blocked_address"),
        ("http://0x7f.0.0.1/", "blocked_address"),
        ("http://0177.0.0.1/", "blocked_address"),
        ("http://8.8.8.8.:80/", "blocked_address"),
        ("https://[::ffff:127.0.0.1]/", "blocked_address"),
    ] {
        assert_eq!(fetch(url, &Limits::default()).unwrap_err().code(), code, "{url}");
    }
}

#[test]
fn https_is_attempted_and_a_server_without_tls_is_an_error() {
    let (port, _) = serve(vec![page(HTML, "plain")]);
    let url = format!("https://jobs.example:{port}/");
    let error = client(port, &[]).fetch(&url, &Limits::default()).unwrap_err();
    assert_eq!(error.code(), "network", "{error}");
}

#[test]
fn limits_status_type_size_and_redirects() {
    let cases = [
        ("HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_owned(), "http_status"),
        (page("Content-Type: image/png\r\n", "x"), "unsupported_format"),
        (page("", "x"), "unsupported_format"),
        (page("Content-Type: text/html\r\nContent-Encoding: gzip\r\n", "x"), "unsupported_format"),
        (page(HTML, &"x".repeat(100)), "too_large"),
    ];
    for (response, code) in cases {
        let (port, _) = serve(vec![response]);
        let limits = Limits { max_bytes: 10, ..Limits::default() };
        let url = format!("http://jobs.example:{port}/");
        assert_eq!(client(port, &[]).fetch(&url, &limits).unwrap_err().code(), code);
    }
    let (port, seen) = serve(vec![redirect("/again"); 7]);
    assert_eq!(get(&client(port, &[]), port).unwrap_err().code(), "limit_exceeded");
    assert_eq!(seen.lock().unwrap().len(), 6);
}
