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
    let corpus_out=std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR")).join("legal-corpus.json");
    if let Some(path)=std::env::var_os("NEXORA_LEGAL_CORPUS") {
        println!("cargo:rerun-if-changed={}",std::path::Path::new(&path).display());
        let data=std::fs::read(path).expect("Read legal corpus");
        assert!(data.len()<=64_000_000,"Legal corpus exceeds size limit");
        std::fs::write(corpus_out,data).expect("Embed legal corpus");
    } else {
        std::fs::write(corpus_out,[]).expect("Create empty development corpus");
    }
    tauri_build::build();
}
