//! Builds the Tailwind stylesheet at compile time with the standalone Tailwind
//! CLI (downloaded and checksum-verified by Topcoat, cached across builds).
//!
//! The CSS is written to `$OUT_DIR/tailwind.css` and embedded into the binary,
//! so the server is a single file with no Node.js toolchain and no asset step.

use std::{fmt::Write as _, fs};

use sha2::{Digest, Sha256};

fn main() {
    topcoat::tailwind::BuildConfig::new()
        .input("styles/app.css")
        .render()
        .expect("Tailwind CSS build failed");

    let out_dir = std::env::var("OUT_DIR").expect("Cargo sets OUT_DIR");
    let css = fs::read(format!("{out_dir}/tailwind.css")).expect("Tailwind wrote its output");

    // Content hashes for cache busting: /static/app.css?v=<hash>. Files are
    // cached forever, so the URL must change whenever the content does.
    println!("cargo:rustc-env=APP_CSS_VERSION={}", short_hash(&css));
    let logo = fs::read("assets/images/logo.svg").expect("the logo exists");
    println!("cargo:rustc-env=LOGO_VERSION={}", short_hash(&logo));
    let admin_js = fs::read("assets/js/admin.js").expect("the admin script exists");
    println!("cargo:rustc-env=ADMIN_JS_VERSION={}", short_hash(&admin_js));
    let share = fs::read("assets/images/share.png").expect("the share picture exists");
    println!("cargo:rustc-env=SHARE_VERSION={}", short_hash(&share));
    for size in [180, 192, 512] {
        let icon = fs::read(format!("assets/images/icon-{size}.png")).expect("the app icons exist");
        println!("cargo:rustc-env=ICON_{size}_VERSION={}", short_hash(&icon));
    }
}

fn short_hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)[..6]
        .iter()
        .fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}
