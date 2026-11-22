// SPDX-License-Identifier: Apache-2.0
//! What the tests hand the suite and use themselves: the server and bucket that
//! `MUNUS_TEST_OBJECT_STORE_URL` names, with the keys in its user part; a prefix of its own for
//! each place, apart from every other test's and every other run's; work run at once as a task of
//! the runtime; and a client of the tests' own beside the anchor's, which reads and writes the
//! anchor's objects as no call of the port can.
//!
//! The tests delete nothing: no delete right is asked of the keys, and a server that the variable
//! names by hand keeps what a run left, which no later run meets, since each place's prefix holds
//! the process's number and the time the test began.

use std::sync::atomic::{AtomicU64, Ordering};

use munus_anchor_object::{Keys, ObjectAnchor, Settings, Style};
use object_store::aws::{AmazonS3, AmazonS3Builder};
use object_store::path::Path;
use object_store::{GetOptions, ObjectStore, PutOptions, PutPayload, RetryConfig};
use store::Error;
use store_suite::Factory;
use tokio::runtime::Runtime;

/// The variable that names the server, its keys and the bucket the tests write in.
pub const VARIABLE: &str = "MUNUS_TEST_OBJECT_STORE_URL";

/// The region every request is signed for: a server other than Amazon S3 takes any.
const REGION: &str = "us-east-1";

/// Holds what the variable names: the endpoint, the bucket and the keys.
struct Named {
    /// The server's address, its scheme, host and port.
    endpoint: String,
    /// The bucket.
    bucket: String,
    /// The access key's id.
    id: String,
    /// The access key's secret.
    secret: String,
}

/// Fails the test in words that name the variable and what to set or install, never its value.
fn unnamed(why: &str) -> ! {
    panic!(
        "the anchor's tests found no object store: `{VARIABLE}` {why}. Set it to the `http` \
         address of a server on the loopback address, its user part the key's id and secret \
         joined by `:` and its path a bucket the tests may write in, or install Docker and run \
         `cargo xtask verify`, which starts one"
    )
}

/// Returns what the variable names, or fails the test in words that do not repeat its value.
fn named() -> Named {
    let url = std::env::var(VARIABLE).unwrap_or_else(|_| unnamed("is unset"));
    let (scheme, rest) = url
        .split_once("://")
        .unwrap_or_else(|| unnamed("names no scheme"));
    let (authority, bucket) = rest
        .split_once('/')
        .unwrap_or_else(|| unnamed("names no bucket"));
    let (keys, host) = authority
        .rsplit_once('@')
        .unwrap_or_else(|| unnamed("names no keys"));
    let (id, secret) = keys
        .split_once(':')
        .unwrap_or_else(|| unnamed("names no secret"));
    if bucket.is_empty() || bucket.contains('/') {
        unnamed("names no bucket, or more than one segment after its host");
    }
    Named {
        endpoint: format!("{scheme}://{host}"),
        bucket: bucket.to_owned(),
        id: id.to_owned(),
        secret: secret.to_owned(),
    }
}

/// Returns the settings of an anchor under `prefix` on the server the variable names.
pub fn settings(prefix: &str) -> Settings {
    let named = named();
    Settings {
        bucket: named.bucket,
        prefix: prefix.to_owned(),
        endpoint: Some(named.endpoint),
        region: REGION.to_owned(),
        style: Style::Path,
        keys: Keys {
            id: named.id,
            secret: named.secret,
            token: None,
        },
    }
}

/// Returns a prefix of the test named `word`, apart from every other test's and every other
/// run's: the word, the process's number and the time, in nanoseconds, at which it was asked.
#[expect(
    clippy::disallowed_methods,
    reason = "a place on a server that outlives a run is told apart by the time its test began"
)]
pub fn prefix(word: &str) -> String {
    let began = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    format!("munus-{word}-{}-{began}", std::process::id())
}

/// Returns a runtime of one thread, with its input and its time, for one test or one writer.
pub fn runtime() -> Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

/// Returns the tests' own client of the bucket, which writes as the anchor never does: a plain
/// overwrite.
pub fn raw() -> AmazonS3 {
    let named = named();
    AmazonS3Builder::new()
        .with_endpoint(named.endpoint)
        .with_bucket_name(named.bucket)
        .with_region(REGION)
        .with_access_key_id(named.id)
        .with_secret_access_key(named.secret)
        .with_allow_http(true)
        .with_retry(RetryConfig {
            max_retries: 0,
            ..RetryConfig::default()
        })
        .build()
        .unwrap()
}

/// Returns the bytes and the `ETag` of the object at `key`, read by the tests' own client, or none
/// where it is missing.
pub async fn object(key: &str) -> Option<(Vec<u8>, Option<String>)> {
    match raw()
        .get_opts(&Path::from(key), GetOptions::default())
        .await
    {
        Ok(got) => {
            let tag = got.meta.e_tag.clone();
            Some((got.bytes().await.unwrap().to_vec(), tag))
        }
        Err(object_store::Error::NotFound { .. }) => None,
        Err(error) => panic!("the tests' own read of an object failed: {error}"),
    }
}

/// Writes `bytes` at `key` by the tests' own client, in place of whatever is there.
pub async fn overwrite(key: &str, bytes: Vec<u8>) {
    raw()
        .put_opts(
            &Path::from(key),
            PutPayload::from(bytes),
            PutOptions::default(),
        )
        .await
        .unwrap();
}

/// A factory of places, each a new anchor under a prefix of its own: the test's prefix and a
/// count.
pub struct Objects {
    /// The prefix every place's opens with, one for each test.
    prefix: String,
    /// How many places it made.
    made: AtomicU64,
}

impl Objects {
    /// Returns the factory of the test named `word`.
    pub fn new(word: &str) -> Self {
        Self {
            prefix: prefix(word),
            made: AtomicU64::new(0),
        }
    }
}

impl Factory for Objects {
    type Place = String;
    type Opened = ObjectAnchor;

    fn place(&self) -> impl Future<Output = Result<String, Error>> + Send {
        let made = self.made.fetch_add(1, Ordering::SeqCst);
        let place = format!("{}/{made}", self.prefix);
        async move {
            ObjectAnchor::new(&settings(&place))
                .await
                .map(|_| place)
                .map_err(Error::from)
        }
    }

    fn open(&self, place: &String) -> impl Future<Output = Result<ObjectAnchor, Error>> + Send {
        let place = place.clone();
        async move {
            ObjectAnchor::at(&settings(&place))
                .await
                .map_err(Error::from)
        }
    }

    fn apart<T, W>(&self, work: W) -> impl Future<Output = T> + Send
    where
        T: Send + 'static,
        W: Future<Output = T> + Send + 'static,
    {
        // Begun at once, as the suite asks, and not at the first poll.
        let task = tokio::spawn(work);
        async move { task.await.unwrap() }
    }
}
