# SPDX-License-Identifier: LGPL-2.1-or-later
# Never merged. pin-next.py displaycaps|both: takes the unreleased fixes by their commits, in Cargo.toml, Cargo.lock and the list of functions.
import re, sys
D, A = "5f6e17e1b5bdbe4fc1f167787eb240b236ccc62c", "71833c895194de47bd6a29af038b8c20a72c7cea"
libs = [("displaycaps", "1.1.1", "1.1.2", D)] + ([("audiocaps", "1.1.6", "1.1.7", A)] if sys.argv[1] == "both" else [])
toml, lock, rs = (open(p).read() for p in ("Cargo.toml", "Cargo.lock", "crates/icecaps-ffi/src/lib.rs"))
f = "crates/icecaps-ffi/syslibs/functions.h"; fn = open(f).read()
def sub(a, b, t, n=None):
    t, k = re.subn(a, b, t); assert k == n if n else k, (a, k); return t
for lib, old, new, sha in libs:
    o = re.escape(old)
    toml = sub(rf'(Stealthx3/{lib}", )tag = "v{o}"', rf'\1rev = "{sha}"', toml)
    lock = sub(rf'version = "{o}"\nsource = "git\+https://github.com/Stealthx3/{lib}\?tag=v{o}#[0-9a-f]+"', f'version = "{new}"\nsource = "git+https://github.com/Stealthx3/{lib}?rev={sha}#{sha}"', lock)
    rs = sub(rf'\("{lib}", "{o}"\)', f'("{lib}", "{new}")', rs, 1)
fn = sub(r'XCB\(xcb_connect, null\)\n', 'XCB(xcb_connect_to_display_with_auth_info, null)\nXCB(xcb_connect_to_fd, null)\n', fn, 1)
if len(libs) == 2:
    lock = sub(r'(name = "audiocaps-backends"\n.*\n.*\ndependencies = \[\n "alsa",\n)', r'\1 "alsa-sys",\n', lock, 1)
    fn = sub(r'ALSA\(snd_config_unref, .*\nALSA\(snd_config_update, .*\nALSA\(snd_config_update_ref, .*\n', 'ALSA(snd_config_update_free, alsa_error, "ALSA_0.9")\nALSA(snd_config_update_r, alsa_error, "ALSA_0.9")\n', fn, 1)
    fn = sub(r'(ALSA\(snd_config_save, )', r'ALSA(snd_config_delete, alsa_error, "ALSA_0.9")\n\1', fn, 1)
for p, t in (("Cargo.toml", toml), ("Cargo.lock", lock), ("crates/icecaps-ffi/src/lib.rs", rs), (f, fn)): open(p, "w").write(t)
