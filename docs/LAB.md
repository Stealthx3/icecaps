# Lab — icecaps
_Standard: VM-LAB-STANDARD v1.4 · Created 2026-12-25_

## Host
- Pool: VMDisks (never libvirt's default pool, VM-LAB-STANDARD §4); `lab.env` sets `LAB_POOL=VMDisks`.
- Machine values come from the machine file; `lab.env` keeps only project values.
- At most 3 IceSuite guests at once across `qemu:///system` and `qemu:///session` (owner, 17 Dec).
  Other projects' guests (`lab-ti-*`, `lab-jobs-*`, `lab-tick-tock-*`) don't count: pass
  `LAB_MAX_GUESTS_IGNORE='lab-ti-* lab-jobs-* lab-tick-tock-*'` to `lab up`, count `qemu:///session` by
  hand, and check `free -g` shows at least 16 GB available first.
- If the SSH agent refuses to sign, run lab commands with `SSH_AUTH_SOCK=`.
- Real host details, if ever needed, go in git-ignored `docs/LAB.local.md`.

## Guest decision (§2)
| Role | Kind | Rule | Note |
|---|---|---|---|
| main | vm | 2 | Rust build and tests; AudioCaps' backends link ALSA, PipeWire, PulseAudio and JACK client libraries; no devices needed (fixtures only) |

## Guests (watch in virt-manager → QEMU/KVM)
| Guest | Kind | Base | vCPU/RAM | Disk | Purpose |
|---|---|---|---|---|---|
| lab-icecaps-main | vm | the suite's Rust image (`LAB_BASE=rust`) | 4 / 6 GB | 24 GB thin overlay in VMDisks | build, tests, parity runs, edid-decode cross-check |

## Provisioning
`scripts/provision.sh`: the PulseAudio and JACK headers the Rust image lacks, edid-decode, Python 3,
and the toolchain `rust-toolchain.toml` pins. Idempotent.

## Host-side step
`tools/parity/export-sources.sh` runs on the host, because the sibling checkouts are there: it only
runs `git show` in them to copy the pinned source files into `build/parity-src/`, which the guest
receives with the working tree.
