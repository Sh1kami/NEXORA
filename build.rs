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
    embed_resource::compile_for(resource, ["nexora"], embed_resource::NONE)
        .manifest_required()
        .expect("could not compile NEXORA Windows resources");
}
