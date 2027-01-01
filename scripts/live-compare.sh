#!/usr/bin/env bash
# SPDX-License-Identifier: LGPL-2.1-or-later
# live-compare.sh OLD_LOCK — before a dependency moves in Cargo.lock: does the bundle still read live
# D-Bus services the same? The other gates replay captures, which never touch zbus, and the lab guests
# have no Bluetooth and no desktop, so a fault there would pass them. Lab main guest only:
#   git show <commit before>:Cargo.lock > build/old.lock
#   icesuite lab put build/old.lock /home/lab/src/build
#   icesuite lab exec 'bash scripts/live-compare.sh build/old.lock'
#   1. the libraries that use a moved crate pass their own tests at their pinned tags with it moved too
#   2. IceCaps built with each lock probes the same live services, a mock BlueZ with one headset
#      (python-dbusmock) and a real headless Mutter: equal answers, and both services really in them
set -uo pipefail
. "$HOME/.cargo/env"
cd "$(dirname "$0")/.."
old="$(realpath "${1:?usage: live-compare.sh OLD_LOCK}")"
fail=0; bad() { echo "live-compare: $*" >&2; fail=1; }
# On disk: /tmp is memory in the guest, and four builds are several GB.
W="$(mktemp -d "$HOME/live-compare.XXXXXX")"
sudo apt-get update -qq >/dev/null 2>&1
sudo DEBIAN_FRONTEND=noninteractive apt-get install -y -qq python3-dbusmock mutter dbus libglib2.0-bin >/dev/null 2>&1 ||
  bad "could not install dbusmock and mutter"

# The registry crates that moved, as "name version" (crates held in one version on both sides).
moved="$(python3 - "$old" Cargo.lock <<'PY'
import re, sys
def read(p):
    d = {}
    for n, v in re.findall(r'name = "(.+)"\nversion = "(.+)"\nsource = "registry', open(p).read()):
        d.setdefault(n, []).append(v)
    return d
a, b = read(sys.argv[1]), read(sys.argv[2])
for n in sorted(b):
    if n in a and a[n] != b[n] and len(a[n]) == len(b[n]) == 1:
        print(n, b[n][0])
PY
)"
echo "moved:"; echo "${moved:-  nothing}" | sed 's/^/  /'

for l in audiocaps displaycaps inputcaps; do
  tag="$(sed -n "s/^$l-ffi = .*tag = \"\([^\"]*\)\".*/\1/p" Cargo.toml)"
  git -c advice.detachedHead=false clone -q --depth 1 -b "$tag" "https://github.com/Stealthx3/$l" "$W/$l" || { bad "no clone of $l $tag"; continue; }
  uses=0
  while read -r n v; do
    [ -n "$n" ] && grep -qx "name = \"$n\"" "$W/$l/Cargo.lock" || continue
    uses=1
    (cd "$W/$l" && cargo update -q -p "$n" --precise "$v") || bad "$l can't take $n $v"
  done <<< "$moved"
  [ $uses = 1 ] || { echo "$l $tag: uses none of them"; continue; }
  (cd "$W/$l" && CARGO_TARGET_DIR="$W/target-$l" cargo test --workspace --locked) > "$W/$l.log" 2>&1; rc=$?
  echo "$l $tag with them: exit $rc, $(awk '/^test result: ok/ {s += $4} END {print s + 0}' "$W/$l.log") tests passed"
  [ $rc = 0 ] || { bad "$l fails"; grep -E 'FAILED|panicked|^error' "$W/$l.log" | head -20; }
  (cd "$W/$l" && cargo clean -q --target-dir "$W/target-$l")
done

mkdir "$W/old"
tar --exclude=./target --exclude=./build --exclude=./fuzz --exclude=./.git -cf - . | tar -C "$W/old" -xf -
cp "$old" "$W/old/Cargo.lock"
(cd "$W/old" && CARGO_TARGET_DIR="$W/target-old" cargo build -q --release --locked -p icecaps-cli) || bad "the build with the old lock failed"
cargo build -q --release --locked -p icecaps-cli || bad "the build with the new lock failed"

cat > "$W/session.sh" <<'S'
set -u; W="$1"
export XDG_RUNTIME_DIR="$W/run" DBUS_SYSTEM_BUS_ADDRESS="$DBUS_SESSION_BUS_ADDRESS"
mkdir -m 700 "$XDG_RUNTIME_DIR"
python3 -m dbusmock --session --template bluez5 > "$W/bluez.log" 2>&1 & bluez=$!
mutter --headless --wayland --no-x11 --wayland-display=ice-0 --virtual-monitor 1920x1080 > "$W/mutter.log" 2>&1 & mutter=$!
for name in org.bluez org.gnome.Mutter.DisplayConfig; do
  gdbus wait --session --timeout 20 "$name" || echo "$name never came up"
done
mock() { gdbus call --session -d org.bluez -o / -m "org.bluez.Mock.$1" "${@:2}" > /dev/null || echo "mock: $1 failed"; }
mock AddAdapter hci0 box; mock AddDevice hci0 00:00:5E:00:53:07 "Live compare headset"; mock ConnectDevice hci0 00:00:5E:00:53:07
# The template's device offers nothing; make it a headset that plays over A2DP with SBC.
python3 - <<'PY' || echo "mock: no headset"
import dbus
bus = dbus.SessionBus()
dev = "/org/bluez/hci0/dev_00_00_5E_00_53_07"
sink = "0000110b-0000-1000-8000-00805f9b34fb"
sbc = lambda *b: dbus.Array([dbus.Byte(x) for x in b], signature="y")
mock = lambda path: dbus.Interface(bus.get_object("org.bluez", path), "org.freedesktop.DBus.Mock")
mock(dev).UpdateProperties("org.bluez.Device1", dbus.Dictionary(
    {"UUIDs": dbus.Array([sink], signature="s"), "ServicesResolved": True, "Icon": "audio-headset"}, signature="sv"))
none = dbus.Array([], signature="(ssss)")
mock("/").AddObject(dev + "/sep1", "org.bluez.MediaEndpoint1", dbus.Dictionary(
    {"UUID": sink, "Codec": dbus.Byte(0), "Capabilities": sbc(0xFF, 0xFF, 2, 53), "Device": dbus.ObjectPath(dev)},
    signature="sv"), none)
mock("/").AddObject(dev + "/sep1/fd0", "org.bluez.MediaTransport1", dbus.Dictionary(
    {"UUID": sink, "Codec": dbus.Byte(0), "Configuration": sbc(0x21, 0x15, 2, 53), "State": "active",
     "Device": dbus.ObjectPath(dev), "Volume": dbus.UInt16(64)}, signature="sv"), none)
PY
export XDG_SESSION_TYPE=wayland WAYLAND_DISPLAY=ice-0 XDG_CURRENT_DESKTOP=GNOME
# The old build twice: what differs between those two is the machine's noise, not the crate's.
for v in old new again; do
  bin="$W/target-old/release/icecaps"; [ "$v" != new ] || bin=target/release/icecaps
  "$bin" probe --options '{"audio":{"deadline_ms":5000},"display":{"deadline_ms":5000},"input":{"deadline_ms":0}}' \
    > "$W/$v.json" 2> "$W/$v.err" || { echo "probe ($v): exit $?"; head -3 "$W/$v.err"; }
done
kill "$bluez" "$mutter"
S
dbus-run-session -- bash "$W/session.sh" "$W"
python3 - "$W" <<'PY' || fail=1
import difflib, json, sys
def load(v):
    return json.load(open(f"{sys.argv[1]}/{v}.json"))
def leaves(x, path=""):
    if isinstance(x, dict):
        for k, v in x.items(): yield from leaves(v, f"{path}/{k}")
    elif isinstance(x, list):
        for i, v in enumerate(x): yield from leaves(v, f"{path}/{i}")
    else: yield path, x
old, new, again = (dict(leaves(load(v))) for v in ("old", "new", "again"))
differ = lambda a, b: {p for p in a.keys() | b.keys() if a.get(p, "(absent)") != b.get(p, "(absent)")}
noise = differ(old, again)
real = sorted(differ(old, new) - noise)
print(f"live answers: {len(new)} values, {len(noise)} change from probe to probe, {len(real)} differ with the new lock")
for p in sorted(noise)[:10]: print("  noise:", p)
for p in real[:40]: print(f"  {p}: {old.get(p, '(absent)')!r} -> {new.get(p, '(absent)')!r}")
bad = bool(real)
# Equal because both read nothing would prove nothing.
for part, word in (("/audio/endpoints", "bluez_device"), ("/audio/endpoints", "sbc"),
                   ("/display/environment", "org.gnome.Mutter.DisplayConfig"), ("/display/endpoints", "Meta-0")):
    hits = [p for p, v in new.items() if p.startswith(part) and word.lower() in f"{p} {v}".lower()]
    print(f"{word!r} in {part[1:]}: {len(hits)} values")
    for p in hits[:3]: print("   ", p, "=", str(new[p])[:120])
    bad |= not hits
sys.exit(bad)
PY
[ $fail = 0 ] && echo "live-compare: PASS" || { echo "live-compare: FAIL (logs in $W)"; tail -n 3 "$W"/bluez.log "$W"/mutter.log; }
exit $fail
