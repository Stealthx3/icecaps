# Releasing IceCaps

Who does what: a session prepares the version pull request; **the owner** decides that the gate is
passed, pushes the tag and publishes the draft. The workflow does the rest and stops at the draft.

1. **Version pull request.** `version` in `Cargo.toml` (and `Cargo.lock`), the changelog's *Unreleased*
   section renamed to `[x.y.z] - date`, and `docs/release-notes/vx.y.z.md`: what's new, the exact versions of
   AudioCaps, DisplayCaps and InputCaps inside, and the known limits in plain words. The changelog says
   `DATE` until the gate is passed, so the check fails until someone sets it. Check it with
   `bash scripts/release-check.sh vx.y.z`.
2. **Gates** on that commit in the lab: `scripts/gate-examples.sh`, `scripts/gate-sandbox.sh` on both guests.
3. **Merge**, and wait for CI on `main` to pass. The release takes only a commit that did.
4. **Tag, the owner's:** `vx.y.z` on that commit.
5. **`.github/workflows/release.yml`** then:
   - checks that tag, version, notes, changelog and pins agree, and that the commit is on `main` with
     CI passed;
   - builds the archive from the tag in the Ubuntu 24.04 container, runs `scripts/package-release.sh`'s
     checks on it and scans it, and every string in its binaries, for personal data;
   - creates a **draft** release with the archive, its SHA-256 and the notes.
6. **Publish, the owner's:** read the draft on GitHub and publish it. Until then nobody else sees it.

**If something is wrong before publishing,** delete the draft, fix it with a new pull request and use the
next version number. A tag that was pushed is never moved.

**The rehearsal.** A version pull request runs the whole workflow without releasing anything: the checks before the
build (with today's date in place of `DATE`), the archive, its scan, handing the files to the draft job, and the same
steps and `gh release create` command as the real one. It can't create a release: its token only reads, and its tag,
`vx.y.z-rehearsal`, doesn't exist, which is the answer it must get. Its archive is named `x.y.z-rehearsal.<run>` and
kept for a day.

**What only the first real tag shows:** that the draft job's token may write, and that the draft can be read back as a
draft. It fails safely: without a draft nothing is public, and the checked archive stays as the run's artifact
`release` for 30 days.

**A fix in one of the three libraries** means a new IceCaps patch release the same way.
`bash scripts/set-pin.sh LIBRARY VERSION` moves the pin everywhere it is written.

A preview for the lab is something else: `.github/workflows/preview.yml` (see `docs/migrating.md`).
