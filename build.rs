fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
    {
        let mut res = winresource::WindowsResource::new();
        if std::path::Path::new("assets/tileherd.ico").exists() {
            res.set_icon("assets/tileherd.ico");
        }
        res.set("ProductName", "tileherd");
        res.set("FileDescription", "tileherd - window auto arranger");
        res.set("LegalCopyright", "MIT OR Apache-2.0");
        if let Err(e) = res.compile() {
            println!("cargo:warning=리소스를 넣지 못했습니다(아이콘·버전 정보 없이 빌드): {e}");
        }
    }
    println!("cargo:rerun-if-changed=assets/tileherd.ico");
}
