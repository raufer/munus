# munus-client

The client of munus: it speaks the wire over HTTP to a munus server, an act, a signal, a read or a wait at a time, and tries an act again under its id until it is answered.

It promises a stable interface, as `munus-wire` does: of munus's crates, only these two do.

The documentation is at <https://docs.rs/munus-client>, and the specification and the guides are in the repository, <https://github.com/raufer/munus>.
