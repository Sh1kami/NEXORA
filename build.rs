fn main() {
    println!("cargo:rerun-if-env-changed=NEXORA_UPDATE_PUBLIC_KEY");
    println!("cargo:rerun-if-env-changed=NEXORA_BUILT_AT");
    println!("cargo:rerun-if-env-changed=NEXORA_BUILD_REVISION");
    println!("cargo:rerun-if-env-changed=NEXORA_CLOUD_ENDPOINT");
    println!("cargo:rerun-if-env-changed=NEXORA_ALLOW_QA_ENDPOINT_OVERRIDE");
    println!("cargo:rerun-if-env-changed=NEXORA_AI_ENDPOINT");
    println!("cargo:rerun-if-env-changed=NEXORA_GOOGLE_CLIENT_ID");
    println!("cargo:rerun-if-env-changed=NEXORA_GOOGLE_DESKTOP_SECRET");
    println!("cargo:rerun-if-env-changed=NEXORA_LEGAL_CORPUS");
    println!("cargo:rerun-if-changed=cloud/endpoint.txt");
    if std::env::var("NEXORA_AI_ENDPOINT").map_or(true, |value| value.trim().is_empty()) {
        println!("cargo:rustc-env=NEXORA_AI_ENDPOINT=https://nexora-ai.nexora-shikami.workers.dev");
    }
    if std::env::var("NEXORA_CLOUD_ENDPOINT").map_or(true, |value| value.trim().is_empty()) {
        let production = include_str!("cloud/endpoint.txt").trim();
        println!("cargo:rustc-env=NEXORA_CLOUD_ENDPOINT={production}");
    }
    embed_legal_corpus();
    embed_vexora();
    tauri_build::build();
}

/// Compress the complete offline catalogue losslessly, preserving the
/// original-byte digest used by existing legal-library.sqlite3 databases.
fn embed_legal_corpus() {
    use flate2::{bufread::GzDecoder, Compression, GzBuilder};
    use sha2::{Digest, Sha256};
    use std::{env, fs, io::{Read, Write}, path::{Path, PathBuf}};

    const LIMIT: u64 = 64_000_000;
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"))
        .join("legal-corpus.json.gz");
    if let Some(path) = env::var_os("NEXORA_LEGAL_CORPUS") {
        println!("cargo:rerun-if-changed={}", Path::new(&path).display());
        let mut raw = Vec::new();
        fs::File::open(path).expect("Open legal corpus")
            .take(LIMIT + 1).read_to_end(&mut raw).expect("Read legal corpus");
        assert!(!raw.is_empty() && raw.len() as u64 <= LIMIT, "Legal corpus size invalid");
        let mut encoder = GzBuilder::new().mtime(0).write(Vec::new(), Compression::best());
        encoder.write_all(&raw).expect("Compress legal corpus");
        let compressed = encoder.finish().expect("Complete legal corpus gzip");
        // Validate the exact single-member gzip before embedding any bytes.
        let mut decoder = GzDecoder::new(compressed.as_slice());
        let mut verified = Vec::new();
        decoder.by_ref().take(LIMIT + 1).read_to_end(&mut verified)
            .expect("Verify compressed legal corpus");
        assert!(decoder.get_ref().is_empty() && verified == raw,
                "Compressed legal corpus does not round-trip exactly");
        let digest = format!("{:x}", Sha256::digest(&raw));
        println!("cargo:rustc-env=NEXORA_LEGAL_CORPUS_SHA256={digest}");
        fs::write(out, compressed).expect("Embed compressed legal corpus");
    } else {
        fs::write(out, []).expect("Create empty development corpus");
        println!("cargo:rustc-env=NEXORA_LEGAL_CORPUS_SHA256=");
    }
}

/// The optional sidecar is part of the signed Nexora.exe, not a mutable installed path.
/// Supplying only a path or only a digest is a build error, including in debug builds.
fn embed_vexora() {
    use sha2::{Digest, Sha256};
    use std::{env, fs, path::PathBuf};

    println!("cargo:rerun-if-env-changed=NEXORA_VEXORA_PATH");
    println!("cargo:rerun-if-env-changed=NEXORA_VEXORA_SHA256");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR")).join("vexora-sidecar.exe");
    let path = env::var_os("NEXORA_VEXORA_PATH").filter(|s| !s.is_empty());
    let checksum = env::var("NEXORA_VEXORA_SHA256").ok().filter(|s| !s.is_empty());
    match (path, checksum) {
        (None, None) => {
            fs::write(out, []).expect("Create empty optional VEXORA blob");
            println!("cargo:rustc-env=NEXORA_VEXORA_SHA256=");
        }
        (Some(path), Some(checksum)) => {
            let path = PathBuf::from(path);
            assert!(path.is_absolute(), "VEXORA path must be absolute");
            assert_eq!(
                path.file_name().and_then(|s| s.to_str()),
                Some("VEXORA-0.1.0-Portable.exe"),
                "Only the pinned VEXORA release artifact is accepted"
            );
            assert!(checksum.len() == 64 && checksum.bytes().all(|v| v.is_ascii_hexdigit()),
                "VEXORA SHA-256 must be a 64-digit independent expected digest");
            println!("cargo:rerun-if-changed={}", path.display());
            let metadata = fs::symlink_metadata(&path).expect("Read VEXORA metadata");
            assert!(metadata.is_file() && !metadata.file_type().is_symlink() &&
                (2..=80_000_000).contains(&metadata.len()), "VEXORA artifact type or size is invalid");
            let data = fs::read(&path).expect("Read pinned VEXORA artifact");
            assert!(data.starts_with(b"MZ") && data.len() as u64 == metadata.len(),
                "Expected Windows executable");
            let actual = format!("{:x}", Sha256::digest(&data));
            assert_eq!(actual, checksum.to_ascii_lowercase(), "VEXORA checksum mismatch");
            fs::write(out, data).expect("Embed verified VEXORA bytes");
            println!("cargo:rustc-env=NEXORA_VEXORA_SHA256={actual}");
        }
        _ => panic!("Supply both NEXORA_VEXORA_PATH and NEXORA_VEXORA_SHA256, or neither"),
    }
}
