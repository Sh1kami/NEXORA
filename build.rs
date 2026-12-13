fn main() {
    println!("cargo:rerun-if-env-changed=NEXORA_CLOUD_ENDPOINT");
    tauri_build::build();
}
