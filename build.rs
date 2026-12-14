fn main() {
    println!("cargo:rerun-if-env-changed=NEXORA_UPDATE_PUBLIC_KEY");
    println!("cargo:rerun-if-env-changed=NEXORA_BUILT_AT");
    println!("cargo:rerun-if-env-changed=NEXORA_BUILD_REVISION");
    println!("cargo:rerun-if-env-changed=NEXORA_CLOUD_ENDPOINT");
    println!("cargo:rerun-if-env-changed=NEXORA_AI_ENDPOINT");
    println!("cargo:rerun-if-env-changed=NEXORA_GOOGLE_CLIENT_ID");
    println!("cargo:rerun-if-env-changed=NEXORA_GOOGLE_DESKTOP_SECRET");
    println!("cargo:rerun-if-changed=cloud/endpoint.txt");
    if std::env::var("NEXORA_AI_ENDPOINT").map_or(true, |value| value.trim().is_empty()) {
        println!("cargo:rustc-env=NEXORA_AI_ENDPOINT=https://nexora-ai.nexora-shikami.workers.dev");
    }
    if std::env::var("NEXORA_CLOUD_ENDPOINT").map_or(true, |value| value.trim().is_empty()) {
        let production = include_str!("cloud/endpoint.txt").trim();
        println!("cargo:rustc-env=NEXORA_CLOUD_ENDPOINT={production}");
    }
    tauri_build::build();
}
