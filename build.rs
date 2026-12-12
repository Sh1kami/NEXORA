fn main() {
    println!("cargo:rerun-if-changed=packaging/nexora.rc");
    println!("cargo:rerun-if-changed=packaging/nexora.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let major = env!("CARGO_PKG_VERSION_MAJOR");
    let minor = env!("CARGO_PKG_VERSION_MINOR");
    let patch = env!("CARGO_PKG_VERSION_PATCH");
    let version = format!("{major},{minor},{patch},0");
    let icon = format!(
        "{}/packaging/nexora.ico",
        env!("CARGO_MANIFEST_DIR").replace('\\', "/")
    );
    let rc = include_str!("packaging/nexora.rc")
        .replace("@VERSION@", &version)
        .replace("@VERSION_TEXT@", env!("CARGO_PKG_VERSION"))
        .replace("@ICON@", &icon);
    let resource = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("nexora.rc");
    std::fs::write(&resource, rc).expect("could not write NEXORA resource source");
    println!("cargo:rerun-if-env-changed=NEXORA_ZIG_RC");
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("gnu") {
        if let Some(zig) = std::env::var_os("NEXORA_ZIG_RC") {
            let output = resource.with_extension("res");
            let mut option = std::ffi::OsString::from("/fo");
            option.push(&output);
            let status = std::process::Command::new(zig)
                .arg("rc")
                .arg(option)
                .arg(&resource)
                .status()
                .expect("could not run the configured Zig resource compiler");
            assert!(
                status.success(),
                "could not compile NEXORA Windows resources with Zig"
            );
            println!("cargo:rustc-link-arg-bin=nexora={}", output.display());
            return;
        }
    }
    embed_resource::compile_for(resource, ["nexora"], embed_resource::NONE)
        .manifest_required()
        .expect("could not compile NEXORA Windows resources");
}
