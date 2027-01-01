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
| snap | vm | 2 | The sandbox gate's snap half: strict confinement needs Ubuntu's AppArmor (`lab.snap.env`, LAB_BASE=noble) |
| main | vm | 2 | Rust build and tests; AudioCaps' backends link ALSA, PipeWire, PulseAudio and JACK client libraries; no devices needed (fixtures only) |

## Guests (watch in virt-manager → QEMU/KVM)
| Guest | Kind | Base | vCPU/RAM | Disk | Purpose |
|---|---|---|---|---|---|
| lab-icecaps-main | vm | the suite's Rust image (`LAB_BASE=rust`) | 4 / 6 GB | 24 GB thin overlay in VMDisks | build, tests, parity runs, edid-decode cross-check, portable build (podman), Flatpak gate |
| lab-icecaps-snap | vm | Ubuntu 24.04 (`LAB_BASE=noble`) | 4 / 6 GB | 16 GB thin overlay in VMDisks | the strict-snap half of the sandbox gate (run it with main shut down: one IceCaps guest at a time) |

## Provisioning
`scripts/provision.sh`: the PulseAudio and JACK headers the Rust image lacks, edid-decode, Python 3,
and the toolchain `rust-toolchain.toml` pins. Idempotent.
It also removes old build output when the guest has less than 12 GB free, and stops if that isn't enough.

## Host-side step
`tools/parity/export-sources.sh` runs on the host, because the sibling checkouts are there: it only
runs `git show` in them to copy the pinned source files into `build/parity-src/`, which the guest
receives with the working tree.

## The shared av guest (P3's scenario captures)
- icesuite-lab's `lab-icesuite-lab-av` (a plain QEMU process, not a libvirt guest) is the only guest
  with the scenarios' audio devices. IceCaps uses it only through `icesuite lab matrix --only
  scenario-captures` (`lab-matrix.json`), so labkit holds its `av` device lock for the whole run, and
  only through labkit's commands plus the libraries' capture commands (`scripts/capture-scenarios.sh`).
  Nothing is installed there; a guest the script starts is shut down at the end. It counts toward
  the 3-guest cap while it runs: count first.
- Then `icesuite lab put build/captures /home/lab/src/build` and
  `icesuite lab run 'bash scripts/import-scenarios.sh'` make `tests/fixtures/scenarios/`.

## A dependency moves in the lock
`scripts/live-compare.sh OLD_LOCK` on the main guest: the bundle with the old and the new lock must
read a mock BlueZ and a real headless Mutter the same. The other gates replay captures, which never
touch D-Bus.

`scripts/live-memory.sh OLD_ARCHIVE NEW_ARCHIVE` on the main guest: probes under valgrind with PipeWire running,
when AudioCaps or its PipeWire crates move. The old archive must hold a known fault (preview.13 does).

`scripts/live-sound.sh flatpak` on the main guest, then `snap` on the snap guest: 20 probes in one process inside the
sandbox with PipeWire running, when AudioCaps, the packaging templates or the staged libraries change.

`scripts/check-syslibs.sh` on the main guest, after `sudo modprobe snd-dummy`: IceCaps with and without the four
libraries it opens itself. CI runs it on every pull request, but has no sound card, so there ALSA's device calls aren't reached.
Debian's cloud kernel, which the guest starts by default, has no sound modules. `linux-image-amd64` is installed for this check
and started once with `grub-reboot`; the default entry stays the cloud kernel.

## Fuzzing
`scripts/fuzz.sh short 60` runs each target for a minute; CI does that on every pull request. The long run
is the lab's, before a release, in one command on the host:

    bash scripts/fuzz-long.sh          # an hour; or a number of seconds

It starts only with at most three other IceSuite guests and 32 GB available, runs all targets side by
side in `lab-icecaps-main`, copies logs, crashing inputs and the corpus to `build/fuzz-long/<time>/` on the
host, and switches the guest off, also after an error. It uses all of the guest's cores, so start it only
when the lab is free for that long. What it finds becomes a test in `crates/icecaps-rules`.
