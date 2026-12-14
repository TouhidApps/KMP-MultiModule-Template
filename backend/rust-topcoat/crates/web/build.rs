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

    // Content hash for cache busting: /static/app.css?v=<hash>.
    let digest = Sha256::digest(&css);
    let version = digest[..6].iter().fold(String::new(), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");
        hex
    });
    println!("cargo:rustc-env=APP_CSS_VERSION={version}");
}
