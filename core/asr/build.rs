//! Links clang's compiler runtime into cargo-linked binaries when whisper (Metal) is on (#129).
//!
//! ggml-metal uses `@available(macOS ...)`, which compiles to calls to
//! `___isPlatformVersionAtLeast` in `libclang_rt.osx.a`. swiftc adds that runtime when it
//! links the Cadence app, but rustc does not, so `cadence-headless` and test binaries
//! failed to link. `-bundle` keeps the archive out of the staticlib (swiftc already
//! supplies it there) while still passing it to every final rustc link.
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=CC");
    let whisper = std::env::var_os("CARGO_FEATURE_WHISPER").is_some();
    let macos = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos");
    if !(whisper && macos) {
        return;
    }
    match clang_runtime_dir() {
        Some(dir) => {
            // Re-run if an Xcode update moves or removes the runtime (clang/21 -> 22).
            println!("cargo:rerun-if-changed={dir}/libclang_rt.osx.a");
            println!("cargo:rustc-link-search=native={dir}");
            println!("cargo:rustc-link-lib=static:-bundle=clang_rt.osx");
        }
        // Degrade, don't die: older toolchains linked fine without it.
        None => println!(
            "cargo:warning=clang runtime dir not found; if linking fails on \
             ___isPlatformVersionAtLeast, see issue #129"
        ),
    }
}

fn clang_runtime_dir() -> Option<String> {
    let cc = std::env::var("CC").unwrap_or_else(|_| "clang".into());
    let out = Command::new(cc).arg("--print-runtime-dir").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let dir = String::from_utf8(out.stdout).ok()?.trim().to_string();
    std::path::Path::new(&dir)
        .join("libclang_rt.osx.a")
        .is_file()
        .then_some(dir)
}
