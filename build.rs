fn main() {
    println!("cargo:rerun-if-env-changed=NEXORA_UPDATE_PUBLIC_KEY");
    println!("cargo:rerun-if-env-changed=NEXORA_CLOUD_ENDPOINT");
    println!("cargo:rerun-if-changed=cloud/endpoint.txt");
    if std::env::var_os("NEXORA_CLOUD_ENDPOINT").is_none() {
        let production = include_str!("cloud/endpoint.txt").trim();
        println!("cargo:rustc-env=NEXORA_CLOUD_ENDPOINT={production}");
    }
    tauri_build::build();
}
