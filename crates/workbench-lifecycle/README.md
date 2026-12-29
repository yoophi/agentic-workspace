# workbench-lifecycle

The client side of a local Agentic Workbench server's lifecycle: find the running server, start it when there is none, verify its identity before sending a credential, call operations and stop it. It does not depend on the server implementation.

Desktop apps normally use `workbench-desktop-client`, which adds window credentials and leases. macOS and Linux only.
