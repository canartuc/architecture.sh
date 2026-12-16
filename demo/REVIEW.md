# Review brief — Preserve component selection

## Change
The architecture map accepts number keys on the opening screen.
Selecting a part highlights its incoming and outgoing connections.

## Evidence
- [Selection behavior](test_architecture.py) covers direct jumps and view changes.
- [Diagram renderer](architecture.py) draws a double border around the selected part.

## Open checks
- [ ] Confirm the highlighted connections are easy to follow in your terminal.

## Human decision
Pending. No changes have been merged.
