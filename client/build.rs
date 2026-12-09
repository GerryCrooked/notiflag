//! Product name and version in the properties of the executable (Explorer, Task Manager, inventory tools).
use std::{env, fs, path::Path};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=NOTIFLAG_APP_NAME");
    println!("cargo:rerun-if-env-changed=NOTIFLAG_BUILD_VERSION");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let name = env::var("NOTIFLAG_APP_NAME").unwrap_or_else(|_| "Notiflag".into()).replace('"', "");
    let version = env::var("NOTIFLAG_BUILD_VERSION").unwrap_or_else(|_| env::var("CARGO_PKG_VERSION").unwrap());
    // 0.8.145 -> 0,8,145,0; anything after a "-" or "+" does not fit into the numeric version.
    let mut numbers: Vec<u16> =
        version.split(['-', '+']).next().unwrap_or("").split('.').map(|n| n.parse().unwrap_or(0)).collect();
    numbers.resize(4, 0);
    let numeric = numbers.iter().map(u16::to_string).collect::<Vec<_>>().join(",");
    let rc = format!(
        r#"1 VERSIONINFO
FILEVERSION {numeric}
PRODUCTVERSION {numeric}
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "{name}"
      VALUE "FileDescription", "{name}"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "notiflag-client"
      VALUE "LegalCopyright", "AGPL-3.0-or-later"
      VALUE "OriginalFilename", "notiflag-client.exe"
      VALUE "ProductName", "{name}"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    );
    let path = Path::new(&env::var("OUT_DIR").unwrap()).join("version.rc");
    fs::write(&path, rc).unwrap();
    // Without a resource compiler (some cross builds) the client still builds, only without these details.
    embed_resource::compile(&path, embed_resource::NONE).manifest_optional().unwrap();
}
