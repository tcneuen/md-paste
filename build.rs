//! Embeds the icon and version details in the exe. Needs the Windows SDK, so
//! it only runs when building on Windows.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=installer/md-paste.ico");
    #[cfg(windows)]
    winresource::WindowsResource::new()
        .set_icon("installer/md-paste.ico")
        .set("ProductName", "md-paste")
        .set("FileDescription", "md-paste")
        .compile()
        .expect("could not embed the icon");
}
