fn main() {
    // macOS での Speech framework と AVFoundation フレームワークをリンク
    #[cfg(target_os = "macos")]
    {
        println!("cargo:rustc-link-lib=framework=Speech");
        println!("cargo:rustc-link-lib=framework=AVFoundation");
        println!("cargo:rustc-link-lib=framework=Foundation");
    }
    
    tauri_build::build()
}
