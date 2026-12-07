# ADR 0002: Prior art and license

## Status

Accepted.

## Context

Two public projects already document the AJAZZ protocol:

- `Rockeyxx/aj179-linux` (MIT), with a detailed protocol document.
- `Geovane2dd/Ajazzy` (GPL-3.0), tested on the AJ179 V2 MAX.

The project should stay MIT, like the author's other tools. Copying GPL code or
GPL documentation text would force the whole project to GPL-3.0.

Protocol facts are not the same as a copyrighted implementation. Captures and
hardware read-back can establish the facts independently.

## Decision

- Keep OpenAjazz under MIT.
- Use public notes only as hypotheses and cross-checks.
- Do not copy GPL code, comments, or documentation text.
- Derive the implementation from captures, USB descriptors and read-back.
- Credit prior art and document the boundary in `docs/REVERSE_ENGINEERING.md`.

## Consequences

- Some questions must be answered with new captures instead of copied answers.
- The project can be reused freely and stays compatible with the author's other
  MIT projects.
- The reverse engineering notes must be written in our own words.
