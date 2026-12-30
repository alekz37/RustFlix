fn main() {
    #[cfg(target_os = "windows")]
    {
        println!("cargo:rerun-if-changed=assets/rustflix_icon.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/rustflix_icon.ico");
        res.set("ProductName", "RustFlix");
        res.set("FileDescription", "RustFlix Video Encoder");
        res.set("OriginalFilename", "RustFlix.exe");
        res.set("InternalName", "RustFlix");
        if let Err(err) = res.compile() {
            println!("cargo:warning=Failed to embed Windows icon/version resource: {err}");
        }
    }
}
