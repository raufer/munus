// SPDX-License-Identifier: Apache-2.0
//! The suite's own bytes for a backup or an export, kept in memory: a sink that keeps each chunk,
//! and a supply that gives them back, cut as they were written or at another size; and the
//! faults a clause needs of either, a sink or a supply that fails, and a supply of what is no
//! backup.

use std::collections::VecDeque;
use std::future::{Ready, ready};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use store::{Error, Sink, Supply};

use crate::factory::give_way;

/// The size at which a supply cuts the bytes otherwise than they were written: odd, so that it
/// falls inside whatever a store writes at once.
pub(crate) const ODD: usize = 4093;

/// Holds the chunks a store wrote out, and fails the write given, counted from 0, where one is.
#[derive(Debug, Default)]
pub(crate) struct Kept {
    /// The chunks, in the order written.
    chunks: Vec<Vec<u8>>,
    /// How many writes were made.
    writes: usize,
    /// The write that answers `unavailable`, or none.
    failing: Option<usize>,
    /// The writer beside which the bytes are taken, the commits it had made when they began, and
    /// how many looks the first chunk waits for its next commit; or none.
    holding: Option<(Arc<Overlap>, u64, u64)>,
}

impl Kept {
    /// Returns a sink whose first chunk waits, for at most `patience` looks, until the writer
    /// beside it has committed once more than it had when the sink was made.
    pub(crate) fn holding(overlap: Arc<Overlap>, patience: u64) -> Self {
        let before = overlap.commits.load(Ordering::SeqCst);
        Self {
            holding: Some((overlap, before, patience)),
            ..Self::default()
        }
    }

    /// Returns a sink whose `n`-th write, from 0, answers that the bytes cannot be kept.
    pub(crate) fn failing(n: usize) -> Self {
        Self {
            failing: Some(n),
            ..Self::default()
        }
    }

    /// Returns a supply of every byte kept, cut as it was written.
    pub(crate) fn as_written(&self) -> Given {
        Given {
            how: "cut as the sink was given them",
            ..Given::of(self.chunks.clone())
        }
    }

    /// Returns a supply of every byte kept, cut every `size` bytes.
    pub(crate) fn cut(&self, size: usize) -> Given {
        let all: Vec<u8> = self.chunks.concat();
        Given {
            how: "cut at another size than the sink was given them",
            ..Given::of(all.chunks(size.max(1)).map(<[u8]>::to_vec).collect())
        }
    }
}

impl Sink for Kept {
    fn write(&mut self, chunk: &[u8]) -> impl Future<Output = Result<(), Error>> + Send {
        let n = self.writes;
        self.writes += 1;
        let holding = if n == 0 { self.holding.take() } else { None };
        let answer = if self.failing == Some(n) {
            Err(Error::Unavailable)
        } else {
            self.chunks.push(chunk.to_vec());
            Ok(())
        };
        async move {
            if let Some((overlap, before, patience)) = holding {
                overlap.committed_within(before + 1, patience).await;
            }
            answer
        }
    }
}

/// Holds what a writer and a copy taken beside it say to each other: whether the copy has begun,
/// how many commits the writer has made, and whether it has ended.
#[derive(Debug, Default)]
pub(crate) struct Overlap {
    /// Whether the copy has begun.
    begun: AtomicBool,
    /// How many commits the writer has made.
    commits: AtomicU64,
    /// Whether the writer has ended, however it ended.
    ended: AtomicBool,
}

impl Overlap {
    /// Says that the copy has begun.
    pub(crate) fn begin(&self) {
        self.begun.store(true, Ordering::SeqCst);
    }

    /// Counts one more commit of the writer.
    pub(crate) fn committed(&self) {
        self.commits.fetch_add(1, Ordering::SeqCst);
    }

    /// Says that the writer has ended.
    pub(crate) fn end(&self) {
        self.ended.store(true, Ordering::SeqCst);
    }

    /// Waits, for at most `patience` looks, until the copy has begun; returns whether it has.
    pub(crate) async fn begun_within(&self, patience: u64) -> bool {
        for _ in 0..patience {
            if self.begun.load(Ordering::SeqCst) {
                return true;
            }
            give_way().await;
        }
        self.begun.load(Ordering::SeqCst)
    }

    /// Waits, for at most `patience` looks, until the writer has made `commits` commits or has
    /// ended.
    pub(crate) async fn committed_within(&self, commits: u64, patience: u64) {
        for _ in 0..patience {
            if self.ended.load(Ordering::SeqCst) || self.commits.load(Ordering::SeqCst) >= commits {
                return;
            }
            give_way().await;
        }
    }
}

/// Gives chunks to a store, and fails the read given, counted from 0, where one is.
#[derive(Debug, Default)]
pub(crate) struct Given {
    /// The chunks still to give.
    chunks: VecDeque<Vec<u8>>,
    /// How many reads were made.
    reads: usize,
    /// The read that answers `unavailable`, or none.
    failing: Option<usize>,
    /// How the bytes are cut, or what they are, in words.
    how: &'static str,
}

impl Given {
    /// Returns how the bytes are cut, or what they are, in words.
    pub(crate) const fn how(&self) -> &'static str {
        self.how
    }

    /// Returns a supply of these chunks, in their order.
    pub(crate) fn of(chunks: Vec<Vec<u8>>) -> Self {
        Self {
            chunks: chunks.into(),
            ..Self::default()
        }
    }

    /// Returns a supply of bytes that are no backup and no export.
    pub(crate) fn nothing_kept() -> Self {
        Self {
            how: "that are no backup and no export",
            ..Self::of(vec![b"these bytes are no backup and no export".to_vec()])
        }
    }

    /// Returns this supply, whose `n`-th read, from 0, answers that the bytes cannot be read.
    pub(crate) fn failing(mut self, n: usize) -> Self {
        self.failing = Some(n);
        self
    }
}

impl Supply for Given {
    fn read(&mut self) -> impl Future<Output = Result<Option<Vec<u8>>, Error>> + Send {
        let n = self.reads;
        self.reads += 1;
        let given: Ready<Result<Option<Vec<u8>>, Error>> = if self.failing == Some(n) {
            ready(Err(Error::Unavailable))
        } else {
            ready(Ok(self.chunks.pop_front()))
        };
        given
    }
}

#[cfg(test)]
mod tests {
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    use store::{Error, Sink, Supply};

    use std::sync::Arc;

    use super::{Given, Kept, Overlap};

    /// Returns what a future gave at its first poll; every future here answers at once.
    fn now<F: Future>(future: F) -> Option<F::Output> {
        match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(given) => Some(given),
            Poll::Pending => None,
        }
    }

    /// Returns every chunk a supply gives, until its end or its first failure.
    fn drained(mut given: Given) -> Vec<Result<Vec<u8>, Error>> {
        let mut all = Vec::new();
        while let Some(read) = now(given.read()) {
            match read {
                Ok(Some(chunk)) => all.push(Ok(chunk)),
                Ok(None) => break,
                Err(error) => {
                    all.push(Err(error));
                    break;
                }
            }
        }
        all
    }

    /// What a sink kept comes back whole, as written or cut at another size.
    ///
    /// Scenario: a sink given three chunks of five, three and four bytes, then read back as
    /// written, and cut every five bytes.
    ///
    /// Expected behavior:
    /// - as written, the three chunks come back in their order;
    /// - cut every five bytes, the same twelve bytes come back as five, five and two.
    #[test]
    fn what_a_sink_kept_comes_back_whole_as_written_or_cut_at_another_size() {
        let mut kept = Kept::default();
        for chunk in [b"abcde".as_slice(), b"fgh", b"ijkl"] {
            assert_eq!(now(kept.write(chunk)), Some(Ok(())));
        }

        let written = drained(kept.as_written());
        let cut = drained(kept.cut(5));

        assert_eq!(
            written,
            [
                Ok(b"abcde".to_vec()),
                Ok(b"fgh".to_vec()),
                Ok(b"ijkl".to_vec())
            ]
        );
        assert_eq!(
            cut,
            [
                Ok(b"abcde".to_vec()),
                Ok(b"fghij".to_vec()),
                Ok(b"kl".to_vec())
            ]
        );
    }

    /// A failing sink and a failing supply each fail at the call named, and nowhere else.
    ///
    /// Scenario: a sink that fails its second write, given three chunks; and a supply of two
    /// chunks that fails its second read.
    ///
    /// Expected behavior:
    /// - the sink keeps the first and the third chunk, and answers `unavailable` to the second;
    /// - the supply gives its first chunk, then answers `unavailable`.
    #[test]
    fn a_failing_sink_and_supply_each_fail_at_the_call_named() {
        let mut kept = Kept::failing(1);
        let answers: Vec<_> = [b"one".as_slice(), b"two", b"three"]
            .into_iter()
            .map(|chunk| now(kept.write(chunk)))
            .collect();
        let given = Given::of(vec![b"x".to_vec(), b"y".to_vec()]).failing(1);

        let read = drained(given);

        assert_eq!(
            answers,
            [Some(Ok(())), Some(Err(Error::Unavailable)), Some(Ok(()))]
        );
        assert_eq!(
            drained(kept.as_written()),
            [Ok(b"one".to_vec()), Ok(b"three".to_vec())]
        );
        assert_eq!(read, [Ok(b"x".to_vec()), Err(Error::Unavailable)]);
    }

    /// A sink held beside a writer answers its first write once the writer has committed again,
    /// or has ended.
    ///
    /// Scenario: a sink made beside a writer that has made two commits, its first write polled
    /// before and after the writer's next commit; and a sink beside a writer that ended with no
    /// further commit.
    ///
    /// Expected behavior:
    /// - before the next commit, the first write is not yet answered;
    /// - after it, the same write is answered, and its chunk is kept;
    /// - beside a writer that ended, the first write is answered at once.
    #[test]
    fn a_sink_held_beside_a_writer_answers_its_first_write_once_the_writer_commits_again() {
        let overlap = Arc::new(Overlap::default());
        overlap.committed();
        overlap.committed();
        let mut kept = Kept::holding(Arc::clone(&overlap), 1_000);
        let ended = Arc::new(Overlap::default());
        ended.end();
        let mut beside_ended = Kept::holding(Arc::clone(&ended), 1_000);
        let mut context = Context::from_waker(Waker::noop());

        let (before, after) = {
            let mut writing = pin!(kept.write(b"one"));
            let before = writing.as_mut().poll(&mut context);
            overlap.committed();
            (before, writing.as_mut().poll(&mut context))
        };
        let at_end = now(beside_ended.write(b"two"));

        assert_eq!(before, Poll::Pending);
        assert_eq!(after, Poll::Ready(Ok(())));
        assert_eq!(drained(kept.as_written()), [Ok(b"one".to_vec())]);
        assert_eq!(at_end, Some(Ok(())));
    }
}
