fn main() {
    // application icon (resource id 1 is what the window and taskbar use)
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/iruka.rc");
        println!("cargo:rerun-if-changed=assets/iruka.ico");
        let _ = embed_resource::compile("assets/iruka.rc", embed_resource::NONE);
    }
}
