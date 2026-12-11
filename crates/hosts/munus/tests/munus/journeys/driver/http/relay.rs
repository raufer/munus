// SPDX-License-Identifier: Apache-2.0
//! The relay between the driver's client and the server it started: a listener on the loopback
//! address that carries each connection's bytes to the server and back, as they are, and drops one
//! connection where the driver armed a fault, as a network that loses a call or its answer would.
//!
//! The client makes each call on a connection of its own, so a fault armed for the next call is
//! taken by the next connection. Under `lose-the-next-answer` the call reaches the server whole,
//! and the server's whole answer is read and thrown away before both sides are closed: the act
//! has landed and its caller is told nothing. Under `fail-the-next-commit` the call's head and
//! half its body reach the server before both sides are closed: the server never reads the call
//! whole, so nothing of it is kept, and its caller is told nothing either. Each fault is a
//! connection dropped, at a point the relay knows by reading each message's head.

use std::io::{self, Read as _, Write as _};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use kit::Fault;

/// The longest the relay waits on either side of a connection, so that no thread it starts
/// outlives a server that stopped answering.
const PATIENCE: Duration = Duration::from_secs(30);

/// The relay: where its listener is, the server it carries to, and the fault armed for the next
/// connection it takes.
pub struct Relay {
    /// The address the client calls.
    address: SocketAddr,
    /// The address of the server it carries each connection to, which a start again moves.
    server: Arc<Mutex<SocketAddr>>,
    /// The fault the next connection takes, where one is armed.
    armed: Arc<Mutex<Option<Fault>>>,
    /// Set once the relay is dropped, so that its listener takes no more connections.
    stopping: Arc<AtomicBool>,
}

impl Relay {
    /// Starts a relay to `server` on a port of the loopback address the system chooses.
    pub fn start(server: SocketAddr) -> io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let address = listener.local_addr()?;
        let armed = Arc::new(Mutex::new(None));
        let stopping = Arc::new(AtomicBool::new(false));
        let server = Arc::new(Mutex::new(server));
        let (taken, stopped, to) = (
            Arc::clone(&armed),
            Arc::clone(&stopping),
            Arc::clone(&server),
        );
        thread::spawn(move || {
            for client in listener.incoming() {
                if stopped.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(client) = client else { continue };
                let fault = taken.lock().unwrap_or_else(PoisonError::into_inner).take();
                let to = *to.lock().unwrap_or_else(PoisonError::into_inner);
                thread::spawn(move || relayed(client, to, fault));
            }
        });
        Ok(Self {
            address,
            server,
            armed,
            stopping,
        })
    }

    /// Returns the address the client calls.
    pub const fn address(&self) -> SocketAddr {
        self.address
    }

    /// Carries each connection it takes from now on to the server at `server`, as after the
    /// server started again at another port: the client calls the same address.
    pub fn retarget(&self, server: SocketAddr) {
        *self.server.lock().unwrap_or_else(PoisonError::into_inner) = server;
    }

    /// Arms `fault` for the next connection the relay takes, and for it alone.
    pub fn arm(&self, fault: Fault) {
        *self.armed.lock().unwrap_or_else(PoisonError::into_inner) = Some(fault);
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        self.stopping.store(true, Ordering::SeqCst);
        // A connection of its own wakes the listener, which then sees it is stopping and ends.
        let _woken = TcpStream::connect(self.address);
    }
}

/// Carries the connection `client` to the server at `to`: as it is with no fault, else dropped
/// where the fault says.
fn relayed(client: TcpStream, to: SocketAddr, fault: Option<Fault>) {
    let Ok(server) = TcpStream::connect(to) else {
        let _closed = client.shutdown(Shutdown::Both);
        return;
    };
    for stream in [&client, &server] {
        let _patient = stream.set_read_timeout(Some(PATIENCE));
    }
    match fault {
        None => passed(client, server),
        Some(Fault::LoseTheNextAnswer) => lost(&client, server),
        Some(Fault::FailTheNextCommit) => broken(client, server),
    }
}

/// Carries bytes both ways until the client closes, then closes the server's side.
fn passed(mut client: TcpStream, mut server: TcpStream) {
    let back = match (client.try_clone(), server.try_clone()) {
        (Ok(mut to), Ok(mut from)) => Some(thread::spawn(move || {
            let _carried = io::copy(&mut from, &mut to);
            let _closed = to.shutdown(Shutdown::Write);
        })),
        _ => None,
    };
    let _carried = io::copy(&mut client, &mut server);
    let _closed = server.shutdown(Shutdown::Both);
    if let Some(back) = back {
        let _joined = back.join();
    }
}

/// Carries the call to the server, reads the server's whole answer and throws it away, then
/// closes both sides: the call landed, and its answer is lost.
fn lost(client: &TcpStream, mut server: TcpStream) {
    let forth = match (client.try_clone(), server.try_clone()) {
        (Ok(mut from), Ok(mut to)) => Some(thread::spawn(move || {
            let _carried = io::copy(&mut from, &mut to);
        })),
        _ => None,
    };
    let _answer = message(&mut server);
    let _closed = client.shutdown(Shutdown::Both);
    let _closed = server.shutdown(Shutdown::Both);
    if let Some(forth) = forth {
        let _joined = forth.join();
    }
}

/// Reads the whole call, carries its head and half its body to the server, then closes both
/// sides: the server never reads the call whole, and keeps nothing of it.
fn broken(mut client: TcpStream, mut server: TcpStream) {
    if let Ok((bytes, head, length)) = message(&mut client) {
        let cut = head.saturating_add(length / 2);
        let _carried = server.write_all(bytes.get(..cut).unwrap_or_default());
    }
    let _closed = server.shutdown(Shutdown::Both);
    let _closed = client.shutdown(Shutdown::Both);
}

/// Reads one HTTP/1.1 message from `stream`, its head and its whole body as its
/// `content-length` gives it, and returns its bytes, the length of its head and that of its body.
fn message(stream: &mut TcpStream) -> io::Result<(Vec<u8>, usize, usize)> {
    let mut bytes = Vec::new();
    let mut chunk = [0_u8; 4_096];
    loop {
        if let Some(end) = bytes.windows(4).position(|four| four == b"\r\n\r\n") {
            let head = end.saturating_add(4);
            let length = content_length(bytes.get(..end).unwrap_or_default());
            if bytes.len() >= head.saturating_add(length) {
                return Ok((bytes, head, length));
            }
        }
        let read = stream.read(&mut chunk)?;
        if read == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        bytes.extend_from_slice(chunk.get(..read).unwrap_or_default());
    }
}

/// The length a message's head gives its body, in its `content-length` header; none where it
/// gives none.
fn content_length(head: &[u8]) -> usize {
    String::from_utf8_lossy(head)
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once(':')?;
            if name.trim().eq_ignore_ascii_case("content-length") {
                value.trim().parse().ok()
            } else {
                None
            }
        })
        .unwrap_or(0)
}
