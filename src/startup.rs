use std::io;
use winreg::{
    enums::{HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE},
    RegKey,
};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE: &str = "NEXORA.Desktop";

fn command(background: bool) -> io::Result<String> {
    let suffix = if background { " --tray" } else { "" };
    Ok(format!(
        "\"{}\"{suffix}",
        std::env::current_exe()?.display()
    ))
}

pub fn enabled() -> io::Result<bool> {
    let key = match RegKey::predef(HKEY_CURRENT_USER).open_subkey(RUN) {
        Ok(key) => key,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(error),
    };
    match key.get_value::<String, _>(VALUE) {
        Ok(current) => Ok(current == command(true)? || current == command(false)?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

pub fn set_enabled(enabled_value: bool) -> io::Result<()> {
    let root = RegKey::predef(HKEY_CURRENT_USER);
    if enabled_value {
        let (key, _) = root.create_subkey(RUN)?;
        key.set_value(VALUE, &command(true)?)
    } else if enabled()? {
        root.open_subkey_with_flags(RUN, KEY_QUERY_VALUE | KEY_SET_VALUE)?
            .delete_value(VALUE)
    } else {
        Ok(())
    }
}
