<!-- begin generated line -->
The driven side: one adapter for each supplier.
<!-- end generated line -->
The layer `infrastructure` of the plane: each crate imports `ports`, `domain` and `utils`, and its one supplier where it has one.

## Map

<!-- begin generated map -->
- [`anchor-file/`](anchor-file/AGENTS.md): the anchor as a file: the store port's anchor kept in one file outside what a backup of the store restores, written whole and never in place.
- [`anchor-object/`](anchor-object/AGENTS.md): the anchor as an object: the store port's anchor kept in one object of an object store, written whole by a conditional write.
- [`store-embedded/`](store-embedded/AGENTS.md): the embedded store: the store's port kept in SQLite, the one crate that reaches it.
- [`store-postgres/`](store-postgres/AGENTS.md): the store on Postgres: the store's port kept in a schema of a database it is given, the one crate that reaches Postgres.
<!-- end generated map -->
