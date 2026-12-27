/// Embeds the app's icon, name and version in the executable. Does nothing when not building for
/// Windows.
fn main() {
    println!("cargo:rerun-if-changed=mimiq.rc");
    println!("cargo:rerun-if-changed=../../assets/app/mimiq.ico");
    let version = [
        concat!("VERSION=\"", env!("CARGO_PKG_VERSION"), "\""),
        concat!(
            "VERSION_NUMBERS=",
            env!("CARGO_PKG_VERSION_MAJOR"),
            ",",
            env!("CARGO_PKG_VERSION_MINOR"),
            ",",
            env!("CARGO_PKG_VERSION_PATCH"),
            ",0"
        ),
    ];
    embed_resource::compile("mimiq.rc", version)
        .manifest_required()
        .unwrap();
}
