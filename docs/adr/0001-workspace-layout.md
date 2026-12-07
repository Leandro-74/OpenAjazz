# ADR 0001: Workspace layout

## Status

Accepted.

## Context

The wire protocol must be reusable by other projects. The transport is
Linux-specific. The GUI is not needed until the backend is validated. A single
crate would mix protocol, OS access and user interface concerns.

## Decision

Use a Rust workspace with three crates:

- `openjazz-protocol`: pure protocol, no I/O.
- `openjazz-core`: HID transport and high-level device API.
- `openjazzctl`: diagnostic CLI.

Add a separate `openjazz-gui` crate later, when the backend is stable.

## Consequences

- The protocol crate can be published or reused independently.
- The CLI is the first user interface and the hardware validation harness.
- The GUI cannot accidentally couple to the transport internals.
- There are more manifests and crate boundaries to maintain.
