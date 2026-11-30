//! Embarque l'icône et les informations de version dans l'exécutable Windows.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");

    // `cfg(windows)` désigne ici l'hôte : winresource n'est une dépendance que là.
    #[cfg(windows)]
    {
        let icon = "../../assets/app-icon/storycraft.ico";
        println!("cargo:rerun-if-changed={icon}");
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
            let mut res = winresource::WindowsResource::new();
            res.set_icon(icon)
                .set("ProductName", "StoryCraft")
                .set("FileDescription", "StoryCraft")
                .set_language(0x040c); // français (France)
            if let Err(e) = res.compile() {
                println!("cargo:warning=icône Windows non embarquée : {e}");
            }
        }
    }
}
