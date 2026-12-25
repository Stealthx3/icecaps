// SPDX-License-Identifier: LGPL-2.1-or-later
//! The bundle's soname. The libraries' own build scripts set theirs only for their own cdylibs.

fn main() {
    // Keep in step with ICECAPS_ABI_VERSION in src/lib.rs and include/icecaps.h.
    println!("cargo:rustc-cdylib-link-arg=-Wl,-soname,libicecaps.so.1");
    println!("cargo:rerun-if-changed=build.rs");
}
