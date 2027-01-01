//! Public addresses: what parses, what a request may name, and which configured address answers it.

use std::net::{IpAddr, Ipv4Addr};

use routes::{Http, Origin, OriginError, OriginSet, PublicUrl};

const PROXY: IpAddr = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1));
const STRANGER: IpAddr = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1));

fn url(text: &str) -> PublicUrl {
    PublicUrl::parse(text, Http::LocalOnly).unwrap()
}

fn named(peer: IpAddr, headers: &[(&str, &[u8])], http: Http) -> Option<String> {
    let values = |name: &'static str| {
        headers
            .iter()
            .filter(move |(key, _)| *key == name)
            .map(|(_, value)| *value)
    };
    Origin::of_request(peer, &[PROXY], values, http).map(|origin| origin.to_string())
}

#[test]
fn a_good_address_is_normalised() {
    for (text, kept) in [
        ("https://app.example.org", "https://app.example.org"),
        ("HTTPS://App.Example.org/", "https://app.example.org"),
        ("https://app.example.org///", "https://app.example.org"),
        ("https://example.org:443/app/", "https://example.org/app"),
        ("https://example.org:0443", "https://example.org"),
        (
            "https://example.org:8443/App/",
            "https://example.org:8443/App",
        ),
        (
            "https://XN--BCHER-KVA.example",
            "https://xn--bcher-kva.example",
        ),
        ("http://localhost:8080", "http://localhost:8080"),
        ("http://localhost:80", "http://localhost"),
        ("http://127.0.0.1/", "http://127.0.0.1"),
        ("http://[0:0:0:0:0:0:0:1]:8080", "http://[::1]:8080"),
        ("https://[2001:DB8::443]", "https://[2001:db8::443]"),
    ] {
        assert_eq!(url(text).as_str(), kept, "{text}");
    }
}

#[test]
fn a_bad_address_is_refused() {
    for text in [
        "",
        "app.example.org",
        "ftp://app.example.org",
        "https://",
        "https://user:pw@app.example.org",
        "https://app.example.org?x=1",
        "https://app.example.org/#token",
        "https://app example.org",
        "https://app.example.org:/",
        "https://app.example.org:0",
        "https://app.example.org:+80",
        "https://app.example.org:80a",
        "https://app.example.org:65536",
        "https://-app.example.org",
        "https://app..example.org",
        "https://app.example.org.",
        "https://app_example.org",
        "https://app.example.org/a//b",
        "https://app.example.org/a/../b",
        "https://app.example.org/%2e",
        "https://[]",
        "https://[::1]x",
        "https://[::1",
        "https://[::1:8080",
        "https://::1",
        "https://127.1",
        "https://0x7f.0.0.1",
        "https://127.0.0.01",
        "https://app.123",
    ] {
        assert_eq!(
            PublicUrl::parse(text, Http::Any),
            Err(OriginError::Malformed),
            "{text}"
        );
    }
    assert_eq!(
        PublicUrl::parse("https://bücher.example", Http::Any),
        Err(OriginError::NonAsciiHost)
    );
    for text in ["http://app.example.org", "http://localhost.example.org"] {
        assert_eq!(
            PublicUrl::parse(text, Http::LocalOnly),
            Err(OriginError::InsecureHttp),
            "{text}"
        );
        assert!(PublicUrl::parse(text, Http::Any).is_ok(), "{text}");
    }
}

#[test]
fn an_origin_takes_no_path() {
    assert!(Origin::parse("https://example.org/", Http::LocalOnly).is_ok());
    assert!(Origin::parse("https://example.org/app", Http::LocalOnly).is_err());
    assert_eq!(
        url("https://example.org/app").origin().as_str(),
        "https://example.org"
    );
}

#[test]
fn a_domain_holds_itself_and_the_names_under_it() {
    for (text, within) in [
        ("https://example.org", true),
        ("https://app.example.org:8443/x", true),
        ("https://badexample.org", false),
        ("https://example.org.evil.test", false),
    ] {
        assert_eq!(
            url(text).origin().is_within("Example.org"),
            within,
            "{text}"
        );
    }
}

#[test]
fn a_link_joins_the_address_and_a_path_without_a_double_slash() {
    let address = url("https://example.org/app/");
    assert_eq!(
        address.link("/items").as_deref(),
        Ok("https://example.org/app/items")
    );
    assert_eq!(address.base().join("/"), "https://example.org/app/");
    assert_eq!(
        url("https://example.org/").base().join("/a"),
        "https://example.org/a"
    );
    for bad in ["items", "//evil.test", ""] {
        assert_eq!(address.link(bad), Err(OriginError::Malformed), "{bad}");
    }
}

#[test]
fn only_a_trusted_proxy_is_believed_about_forwarding() {
    let headers: &[(&str, &[u8])] = &[
        ("host", b"inner.example.org"),
        ("x-forwarded-host", b"evil.test, app.example.org"),
        ("x-forwarded-proto", b"https"),
    ];
    assert_eq!(
        named(PROXY, headers, Http::LocalOnly).as_deref(),
        Some("https://app.example.org")
    );
    assert_eq!(
        named(STRANGER, headers, Http::LocalOnly).as_deref(),
        Some("https://inner.example.org")
    );
    let mapped: IpAddr = "::ffff:10.0.0.1".parse().unwrap();
    assert_eq!(
        named(mapped, headers, Http::LocalOnly).as_deref(),
        Some("https://app.example.org")
    );
}

#[test]
fn the_last_header_line_wins() {
    let headers: &[(&str, &[u8])] = &[
        ("x-forwarded-host", b"evil.test"),
        ("x-forwarded-host", b"app.example.org"),
    ];
    assert_eq!(
        named(PROXY, headers, Http::LocalOnly).as_deref(),
        Some("https://app.example.org")
    );
    // An unreadable last line does not hand over to the one the caller sent.
    let unreadable: &[(&str, &[u8])] = &[
        ("x-forwarded-host", b"evil.test"),
        ("x-forwarded-host", b"\xff"),
    ];
    assert_eq!(named(PROXY, unreadable, Http::LocalOnly), None);
}

#[test]
fn a_request_without_a_forwarded_scheme_is_https_away_from_this_machine() {
    assert_eq!(
        named(STRANGER, &[("host", b"localhost:8080")], Http::LocalOnly).as_deref(),
        Some("http://localhost:8080")
    );
    assert_eq!(
        named(STRANGER, &[("host", b"a.example.org")], Http::Any).as_deref(),
        Some("https://a.example.org")
    );
}

#[test]
fn headers_that_are_no_origin_name_nothing() {
    let cases: &[&[(&str, &[u8])]] = &[
        &[],
        &[("host", b"a.example.org/path")],
        &[("host", b"a.example.org/")],
        &[("host", b"user@a.example.org")],
        &[("host", b"evil.test, a.example.org")],
        &[("host", b"a.example.org"), ("x-forwarded-proto", b"ftp")],
        &[("host", b"a.example.org"), ("x-forwarded-proto", b"http")],
    ];
    for headers in cases {
        assert_eq!(named(PROXY, headers, Http::LocalOnly), None, "{headers:?}");
    }
    assert_eq!(
        named(PROXY, cases[6], Http::Any).as_deref(),
        Some("http://a.example.org")
    );
}

#[test]
fn a_request_picks_only_a_configured_address() {
    let set = OriginSet::new(
        Some(url("https://main.example.org")),
        [url("https://alias.example.org/app")],
    )
    .with_fallback(Some(url("https://env.example.org")));
    for (asked, picked) in [
        ("https://alias.example.org", "https://alias.example.org/app"),
        ("https://env.example.org", "https://env.example.org"),
        ("https://evil.test", "https://main.example.org"),
    ] {
        let origin = Origin::parse(asked, Http::LocalOnly).unwrap();
        assert_eq!(
            set.for_request(Some(&origin)).map(PublicUrl::as_str),
            Some(picked),
            "{asked}"
        );
    }
    assert_eq!(set.for_request(None), set.main());
}

#[test]
fn the_fallback_is_the_main_address_only_when_none_is_chosen() {
    let fallback = url("https://env.example.org");
    let set = OriginSet::new(None, [url("https://alias.example.org")])
        .with_fallback(Some(fallback.clone()));
    assert_eq!(set.main(), Some(&fallback));
    assert_eq!(OriginSet::default().main(), None);
}

#[test]
fn an_origin_header_is_allowed_only_when_configured() {
    let set = OriginSet::new(Some(url("https://main.example.org/app")), []);
    assert!(set.is_allowed("https://main.example.org"));
    assert!(set.is_allowed("https://MAIN.example.org:443"));
    for other in [
        "null",
        "",
        "http://main.example.org",
        "https://main.example.org:8443",
        "https://main.example.org.evil.test",
        "https://main.example.org/app",
    ] {
        assert!(!set.is_allowed(other), "{other}");
    }
}

#[test]
fn origin_error_display_messages_are_kept() {
    assert_eq!(
        OriginError::Malformed.to_string(),
        "not an address: want `http(s)://host[:port][/path]`"
    );
    assert_eq!(
        OriginError::InsecureHttp.to_string(),
        "plain `http` is accepted for this machine only: use `https`"
    );
    assert_eq!(
        OriginError::NonAsciiHost.to_string(),
        "the host name is not ASCII: write it in its `xn--` form"
    );
}

#[test]
fn origin_host_returns_normalized_host_without_scheme_or_port() {
    let origin = Origin::parse("https://App.Example.org:8443/", Http::LocalOnly).unwrap();
    assert_eq!(origin.host(), "app.example.org");
    let ipv6 = Origin::parse("https://[2001:DB8::1]:8443", Http::LocalOnly).unwrap();
    assert_eq!(ipv6.host(), "[2001:db8::1]");
}

#[test]
fn public_url_display_formats_normalized_url() {
    assert_eq!(
        url("https://Example.org/app/").to_string(),
        "https://example.org/app"
    );
}

#[test]
fn unsafe_characters_in_path_are_refused() {
    for text in [
        "https://app.example.org/a b",
        "https://app.example.org/a\x07b",
    ] {
        assert_eq!(
            PublicUrl::parse(text, Http::Any),
            Err(OriginError::Malformed),
            "{text}"
        );
    }
}

#[test]
fn hex_last_label_host_is_refused() {
    for text in ["https://app.0x1", "https://app.0X1"] {
        assert_eq!(
            PublicUrl::parse(text, Http::Any),
            Err(OriginError::Malformed),
            "{text}"
        );
    }
}

#[test]
fn origin_drift_reports_missing_addresses_and_unused_entries() {
    let set = OriginSet::new(
        Some(url("https://main.example.org/app")),
        [
            url("https://alias.example.org:8443"),
            url("https://missing.example.org/portal"),
            url("https://[2001:DB8::1]"),
        ],
    );
    let drift = set.drift([
        "MAIN.EXAMPLE.ORG.",
        "main.example.org",
        "alias.example.org",
        "[2001:db8::1]",
        "OLD.EXAMPLE.ORG.",
        "old.example.org",
        "",
        "   ",
        ".",
    ]);
    assert!(!drift.is_empty());
    assert_eq!(drift.missing, [url("https://missing.example.org/portal")]);
    assert_eq!(drift.unused, ["old.example.org"]);

    let clean = set.drift([
        "main.example.org",
        "alias.example.org",
        "missing.example.org",
        "[2001:db8::1]",
        "",
    ]);
    assert!(clean.is_empty());
    assert!(OriginSet::default().drift(Vec::<String>::new()).is_empty());
    assert_eq!(set.urls().count(), 4);
}
