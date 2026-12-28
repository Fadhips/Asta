fn main() {
    if std::env::var("TARGET").as_deref() == Ok("x86_64-pc-windows-gnu") {
        println!("cargo:rerun-if-changed=assets/asta.ico");
        println!("cargo:rerun-if-changed=packaging/asta.rc");
        let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("icon.o");
        let status = std::process::Command::new("x86_64-w64-mingw32-windres")
            .args(["packaging/asta.rc", "-O", "coff", "-o"])
            .arg(&out)
            .status()
            .expect("MinGW windres");
        assert!(status.success());
        println!("cargo:rustc-link-arg={}", out.display());
    }
}
