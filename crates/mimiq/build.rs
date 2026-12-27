/// Embeds the app's icon in the executable. Does nothing when not building for Windows.
fn main() {
    println!("cargo:rerun-if-changed=mimiq.rc");
    println!("cargo:rerun-if-changed=../../assets/app/mimiq.ico");
    embed_resource::compile("mimiq.rc", embed_resource::NONE)
        .manifest_required()
        .unwrap();
}
