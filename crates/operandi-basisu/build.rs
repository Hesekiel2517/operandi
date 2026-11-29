//! Compiles the vendored Basis Universal transcoder (KTX2 only, with
//! Zstandard's single-file decoder for UASTC supercompression) plus
//! Operandi's C shim into one static library with the `cc` crate, so no
//! CMake or system library is needed on any platform.
use std::path::PathBuf;

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let vendor = root.join("vendor/basis_universal");
    println!("cargo:rerun-if-changed=shim");
    println!("cargo:rerun-if-changed=vendor");
    // Zstandard's decoder is C; compiled on its own.
    let mut zstd = cc::Build::new();
    zstd.file(vendor.join("zstd/zstddeclib.c"))
        .warnings(false)
        .compile("operandi_basisu_zstd");
    let mut build = cc::Build::new();
    build
        .cpp(true)
        .std("c++17")
        .file(vendor.join("transcoder/basisu_transcoder.cpp"))
        .file(root.join("shim/operandi_basisu.cpp"))
        .include(vendor.join("transcoder"))
        .include(root.join("shim"))
        .define("BASISD_SUPPORT_KTX2", "1")
        .define("BASISD_SUPPORT_KTX2_ZSTD", "1")
        .warnings(false);
    if build.get_compiler().is_like_msvc() {
        build.flag("/EHsc");
    } else {
        build.flag_if_supported("-fno-strict-aliasing");
    }
    build.compile("operandi_basisu");
}
