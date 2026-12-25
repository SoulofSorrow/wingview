//! Gives the Windows program its icon and version information.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon("assets/icon.ico")
        .set("FileDescription", "WingView, unofficial info display for Star Citizen")
        .set("ProductName", "WingView");
    if let Err(error) = resource.compile() {
        panic!("compiling the Windows resources: {error}");
    }
}
