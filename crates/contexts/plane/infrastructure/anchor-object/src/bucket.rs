// SPDX-License-Identifier: Apache-2.0
//! The requests the anchor makes of its bucket, one trait, so that the one write states them in
//! their order and a test holds that order; and the real ones, over the client of S3's protocol.
//!
//! There are three: a read of an object's bytes and its `ETag` in one request, a create that the
//! server refuses where an object is, and an update that it refuses unless the object still has
//! the `ETag` given. A write is never made any other way: no plain overwrite, and no delete.
//!
//! The client is built with its retries off. It would send a write again after an answer of 5xx,
//! 429 or 408, and an update after a 409, and after a request's timeout where the request is
//! marked idempotent, which a conditional write is not: a write sent again after the first landed
//! comes back refused, as a lost race, and the anchor's rule would then refuse its own write.
//! With no retry, a failure whose outcome is not known is [`Put::Failed`], which the anchor
//! answers as unavailable, and its caller reads again. That the client sends nothing twice is
//! held by review: no test of behaviour sees a resent request. So is that the client signs the
//! body's hash, `with_unsigned_payload(false)`, which is what refuses a write cut short: no test
//! cuts one.

use object_store::aws::{AmazonS3, AmazonS3Builder, S3ConditionalPut};
use object_store::path::Path;
use object_store::{
    GetOptions, ObjectStore, PutMode, PutOptions, PutPayload, RetryConfig, UpdateVersion,
};

use store::Error;

use crate::settings::{Settings, Style, Transport};

/// Names what a read of an object answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Got {
    /// The object's bytes, and its `ETag` where the server gave one.
    Held {
        /// Every byte of the object.
        bytes: Vec<u8>,
        /// Its `ETag`.
        tag: Option<String>,
    },
    /// No object is at the key.
    Missing,
    /// The request failed, or its answer was lost.
    Failed,
}

/// Names what a conditional write answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Put {
    /// The object holds the bytes written.
    Landed,
    /// The server refused it on its condition: an object was there for a create, or the object
    /// no longer had the `ETag` given for an update. Another writer wrote first.
    Lost,
    /// The request failed, or its answer was lost: whether it landed is not known.
    Failed,
}

/// Names the requests the anchor makes of its bucket.
pub(crate) trait Bucket {
    /// Returns an object's bytes and its `ETag`, read in one request.
    fn get(&self, key: &Path) -> impl Future<Output = Got> + Send;

    /// Writes an object at a key where none is, refused where one is.
    fn create(&self, key: &Path, bytes: Vec<u8>) -> impl Future<Output = Put> + Send;

    /// Writes an object in place of one that has the `ETag` given, refused where it has another or
    /// where none is.
    fn update(&self, key: &Path, bytes: Vec<u8>, tag: String) -> impl Future<Output = Put> + Send;
}

/// A bucket of a server that speaks S3's protocol, through the client.
#[derive(Debug)]
pub(crate) struct S3(AmazonS3);

impl S3 {
    /// Returns the bucket the settings name, its client built with the settings' keys alone and
    /// its retries off.
    ///
    /// # Errors
    ///
    /// [`Error::Unavailable`] when the client refuses its settings, which
    /// [`crate::settings::checked`] has checked before; its words are not kept, so that nothing
    /// of the keys is.
    pub(crate) fn new(settings: &Settings, transport: Transport) -> Result<Self, Error> {
        let keys = &settings.keys;
        let mut builder = AmazonS3Builder::new()
            .with_bucket_name(&settings.bucket)
            .with_region(&settings.region)
            .with_access_key_id(&keys.id)
            .with_secret_access_key(&keys.secret)
            .with_virtual_hosted_style_request(match settings.style {
                Style::Path => false,
                Style::VirtualHosted => true,
            })
            .with_allow_http(match transport {
                Transport::Plain => true,
                Transport::Tls => false,
            })
            // The body's hash is signed, so a write cut short is refused by the server.
            .with_unsigned_payload(false)
            .with_conditional_put(S3ConditionalPut::ETagMatch)
            .with_retry(RetryConfig {
                max_retries: 0,
                ..RetryConfig::default()
            });
        if let Some(token) = &keys.token {
            builder = builder.with_token(token);
        }
        if let Some(endpoint) = &settings.endpoint {
            builder = builder.with_endpoint(endpoint);
        }
        builder.build().map(Self).map_err(|_| Error::Unavailable)
    }

    /// Writes `bytes` at `key` under `mode`, and says what the server answered.
    async fn put(&self, key: &Path, bytes: Vec<u8>, mode: PutMode) -> Put {
        let options = PutOptions::from(mode);
        match self.0.put_opts(key, PutPayload::from(bytes), options).await {
            Ok(_) => Put::Landed,
            Err(
                object_store::Error::AlreadyExists { .. }
                | object_store::Error::Precondition { .. }
                | object_store::Error::NotModified { .. },
            ) => Put::Lost,
            Err(_) => Put::Failed,
        }
    }
}

impl Bucket for S3 {
    async fn get(&self, key: &Path) -> Got {
        match self.0.get_opts(key, GetOptions::default()).await {
            Ok(got) => {
                let tag = got.meta.e_tag.clone();
                match got.bytes().await {
                    Ok(bytes) => Got::Held {
                        bytes: bytes.to_vec(),
                        tag,
                    },
                    Err(_) => Got::Failed,
                }
            }
            Err(object_store::Error::NotFound { .. }) => Got::Missing,
            Err(_) => Got::Failed,
        }
    }

    async fn create(&self, key: &Path, bytes: Vec<u8>) -> Put {
        self.put(key, bytes, PutMode::Create).await
    }

    async fn update(&self, key: &Path, bytes: Vec<u8>, tag: String) -> Put {
        let version = UpdateVersion {
            e_tag: Some(tag),
            version: None,
        };
        self.put(key, bytes, PutMode::Update(version)).await
    }
}
