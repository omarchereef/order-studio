//! The icon and the version inside OrderStudio.exe.
fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_none() { return; }
    let mut r = winresource::WindowsResource::new();
    r.set_icon("assets/icon.ico").set("ProductName", "Order Studio").set("FileDescription", "Order Studio").set("CompanyName", "Omar Chereef");
    r.compile().expect("the details of the exe");
}
