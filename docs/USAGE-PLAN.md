# Usage Plan — icecaps
_Standard: TOKEN-USAGE-OPTIMIZATION-STANDARD v1.3 · Created 2026-12-25 · Modelled on InputCaps' plan_
_Plan: Claude Max · weekly reset Wednesday ~21:00 Pacific · a small project by design (the libraries probe; IceCaps composes)_

## Routing (A)
| Task type | Tier | Effort | Why |
|---|---|---|---|
| P0 parity design (vector sources, facts schema, reference decoder) | opus | high | every library's CI pins it; expensive to change once pinned |
| P2 bundle API (`icecaps.h`, `icecaps_probe`, combined snapshot and schema) | opus | high | the ABI apps link; reviewed in a refinement pass |
| Executing planned work (runner, CLI, examples, pass-through tests) | opus (this session) or sonnet | medium | agreed design with tests |
| P3 cross-check rules and fixtures | sonnet | medium | spec-driven once the links model exists |
| Lab runs, gate runs | haiku | low | run and report failures only |
| Refinement-pass review | fable | owner's pick | read-only review only (owner, 24 Dec); changes no files |

## Agents (B)
None defined yet. Wide read-only searches only; every brief carries the §4.1 usage block.

## Tools (C)
| Tool | Path | Scope | Replaces |
|---|---|---|---|
| export-sources | tools/parity/export-sources.sh | project | copying fixtures out of three repositories by hand (host, `git show` only) |
| build | tools/parity/build.py | project | assembling vectors, placeholders, hashes and expected answers by hand |
| edid_facts | tools/parity/edid_facts.py | project | decoding each vector by hand for the expected answers |
| oracle-check | tools/parity/oracle-check.sh | project | comparing the expected answers with edid-decode by hand |
| icecaps-parity | crates/icecaps-parity | project | running both libraries over every vector and diffing by hand |

## Slides
None yet.
