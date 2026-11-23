// SPDX-License-Identifier: Apache-2.0
//! The checks of an anchor's settings, made before the server is asked anything, and what the
//! keys print.

use super::{Keys, Settings, Style, Transport, checked};
use crate::unopened::Unopened;

/// Returns settings the anchor takes, for a server on the loopback address in plain `http`.
fn taken() -> Settings {
    Settings {
        bucket: "munus".to_owned(),
        prefix: "plane/one".to_owned(),
        endpoint: Some("http://127.0.0.1:7070".to_owned()),
        region: "us-east-1".to_owned(),
        style: Style::Path,
        keys: Keys {
            id: "the-id".to_owned(),
            secret: "the-secret".to_owned(),
            token: Some("the-token".to_owned()),
        },
    }
}

/// Returns the settings taken with their endpoint replaced.
fn at(endpoint: Option<&str>) -> Settings {
    Settings {
        endpoint: endpoint.map(str::to_owned),
        ..taken()
    }
}

/// An endpoint is taken over TLS anywhere, and in plain `http` on the loopback address alone.
///
/// Scenario: settings that differ only in their endpoint: none, `https` to a host that is not the
/// loopback address, and plain `http` to `127.0.0.1`, to `[::1]` and to `localhost` written in
/// capitals, each with a port and a path.
///
/// Expected behavior:
/// - none and `https` go over TLS;
/// - each of the three loopback endpoints goes in plain HTTP.
#[test]
fn an_endpoint_is_taken_over_tls_anywhere_and_in_plain_http_on_the_loopback_alone() {
    let endpoints = [
        None,
        Some("https://objects.example.com"),
        Some("http://127.0.0.1:7070/"),
        Some("http://[::1]:7070"),
        Some("http://LOCALHOST:9000/base"),
    ];

    let transports = endpoints.map(|endpoint| checked(&at(endpoint)));

    assert_eq!(
        transports,
        [
            Ok(Transport::Tls),
            Ok(Transport::Tls),
            Ok(Transport::Plain),
            Ok(Transport::Plain),
            Ok(Transport::Plain),
        ]
    );
}

/// Plain `http` to a host that is not the loopback address is refused, as is an address that is
/// not of `http` or `https`, or that holds keys.
///
/// Scenario: settings that differ only in their endpoint: plain `http` to `10.0.0.1`, to
/// `127.0.0.2` and to `localhost.example.com`; `ftp`; an address with no scheme; `http://` with
/// no host; and `https` with a user and a password before its host.
///
/// Expected behavior:
/// - the three plain ones are each refused as `Plain`, naming their host;
/// - the other four are each refused as `Endpoint`, naming the endpoint.
#[test]
fn plain_http_elsewhere_and_an_address_that_is_not_one_are_refused() {
    // Built from its parts, so that no line of the tree reads as a credential.
    let keyed = format!("https://{}@objects.example.com", ["id", "secret"].join(":"));
    let endpoints = [
        "http://10.0.0.1:7070",
        "http://127.0.0.2",
        "http://localhost.example.com",
        "ftp://127.0.0.1",
        "127.0.0.1:7070",
        "http://",
        keyed.as_str(),
    ];

    let refused = endpoints.map(|endpoint| checked(&at(Some(endpoint))));

    let plain = |host: &str| {
        Err(Unopened::Plain {
            host: host.to_owned(),
        })
    };
    let endpoint = |endpoint: &str| {
        Err(Unopened::Endpoint {
            endpoint: endpoint.to_owned(),
        })
    };
    assert_eq!(
        refused,
        [
            plain("10.0.0.1"),
            plain("127.0.0.2"),
            plain("localhost.example.com"),
            endpoint("ftp://127.0.0.1"),
            endpoint("127.0.0.1:7070"),
            endpoint("http://"),
            endpoint(&keyed),
        ]
    );
}

/// A prefix is whole segments with no `/` at either end, or none.
///
/// Scenario: settings that differ only in their prefix: none, `one`, `plane/one`, `/plane`,
/// `plane/`, `plane//one` and `plane/../one`.
///
/// Expected behavior:
/// - the first three are taken;
/// - each of the other four is refused as `Prefix`, naming it.
#[test]
fn a_prefix_is_whole_segments_with_no_slash_at_either_end() {
    let prefixes = [
        "",
        "one",
        "plane/one",
        "/plane",
        "plane/",
        "plane//one",
        "plane/../one",
    ];

    let found = prefixes.map(|prefix| {
        checked(&Settings {
            prefix: prefix.to_owned(),
            ..taken()
        })
    });

    let refused = |prefix: &str| {
        Err(Unopened::Prefix {
            prefix: prefix.to_owned(),
        })
    };
    assert_eq!(
        found,
        [
            Ok(Transport::Plain),
            Ok(Transport::Plain),
            Ok(Transport::Plain),
            refused("/plane"),
            refused("plane/"),
            refused("plane//one"),
            refused("plane/../one"),
        ]
    );
}

/// A setting left empty is refused by its own member, in the order of the fields.
///
/// Scenario: the settings taken, each with one field emptied: the bucket, the region, the keys'
/// id and the keys' secret; and settings with every one of them empty.
///
/// Expected behavior:
/// - the bucket is refused as `Bucket`, the region as `Region`, and an empty id or secret as
///   `Keys`;
/// - with all four empty, the bucket's refusal comes first;
/// - settings with no token are taken.
#[test]
fn a_setting_left_empty_is_refused_by_its_own_member_in_the_order_of_the_fields() {
    let mut keys = taken().keys;
    keys.id.clear();
    let no_id = keys;
    let mut keys = taken().keys;
    keys.secret.clear();
    let no_secret = keys;
    let cases = [
        Settings {
            bucket: String::new(),
            ..taken()
        },
        Settings {
            region: String::new(),
            ..taken()
        },
        Settings {
            keys: no_id.clone(),
            ..taken()
        },
        Settings {
            keys: no_secret,
            ..taken()
        },
        Settings {
            bucket: String::new(),
            region: String::new(),
            keys: no_id,
            ..taken()
        },
    ];
    let mut tokenless = taken();
    tokenless.keys.token = None;

    let found = cases.map(|settings| checked(&settings));

    assert_eq!(
        found,
        [
            Err(Unopened::Bucket),
            Err(Unopened::Region),
            Err(Unopened::Keys),
            Err(Unopened::Keys),
            Err(Unopened::Bucket),
        ]
    );
    assert_eq!(checked(&tokenless), Ok(Transport::Plain));
}

/// The keys print their id alone, and neither the secret nor the token.
///
/// Scenario: the settings taken, whose keys are the id `the-id`, the secret `the-secret` and the
/// token `the-token`, printed for debugging, alone and within the settings.
///
/// Expected behavior:
/// - the keys print as `Keys { id: "the-id", secret: "<redacted>", token: Some("<redacted>") }`;
/// - the settings print the id and neither the secret nor the token.
#[test]
fn the_keys_print_their_id_alone_and_neither_the_secret_nor_the_token() {
    let settings = taken();

    let keys = format!("{:?}", settings.keys);
    let whole = format!("{settings:?}");

    assert_eq!(
        keys,
        "Keys { id: \"the-id\", secret: \"<redacted>\", token: Some(\"<redacted>\") }"
    );
    assert!(whole.contains("the-id"), "{whole}");
    assert!(
        !whole.contains("the-secret") && !whole.contains("the-token"),
        "{whole}"
    );
}
