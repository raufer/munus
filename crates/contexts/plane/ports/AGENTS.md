<!-- begin generated line -->
Traits that application calls and infrastructure implements.
<!-- end generated line -->
The layer `ports` of the plane: it imports `domain` and `utils`; a suite or a fake also imports its port.

## Map

<!-- begin generated map -->
- [`store/`](store/AGENTS.md): the store's port: what the plane asks of a store, call by call in its groups, and the anchor kept outside what a backup restores.
- [`store-suite/`](store-suite/AGENTS.md): the storage suite: a function for each clause of what a store must give, which each store's tests run, and the wrapper that injects faults at the port's edge.
<!-- end generated map -->
