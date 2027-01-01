// SPDX-License-Identifier: LGPL-2.1-or-later
//! The bundle's soname. The libraries' own build scripts set theirs only for their own cdylibs.

fn main() {
    // Keep in step with ICECAPS_ABI_VERSION in src/lib.rs and include/icecaps.h.
    println!("cargo:rustc-cdylib-link-arg=-Wl,-soname,libicecaps.so.1");
    println!("cargo:rerun-if-changed=build.rs");
    // The linker wrapper adds these (scripts/link-gcc.sh); Cargo only sees them here.
    println!("cargo:rerun-if-changed=syslibs");
    println!("cargo:rerun-if-changed=../../scripts/link-gcc.sh");
    println!("cargo:rerun-if-env-changed=ICECAPS_SYSLIBS");
    // A preview build names itself (scripts/package-release.sh, .github/workflows/preview.yml).
    println!("cargo:rerun-if-env-changed=ICECAPS_VERSION");
}
