//! Embeds the icon, manifest and version info.

use std::env;

fn main() {
    println!("cargo:rerun-if-changed=assets");
    let macros = ["MAJOR", "MINOR", "PATCH"].map(|part| {
        let value = env::var(format!("CARGO_PKG_VERSION_{part}")).unwrap();
        format!("VER_{part}={value}")
    });
    // Tests need the manifest too: TaskDialogIndirect exists only in comctl32 v6.
    embed_resource::compile_for_everything("assets/app.rc", macros)
        .manifest_required()
        .unwrap();
}
