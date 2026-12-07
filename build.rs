//! Bettet unter Windows das Programmsymbol (die 58-Plakette) und die
//! Versionsangaben in die EXE ein. Auf anderen Systemen tut es nichts.

fn main() {
    println!("cargo:rerun-if-changed=assets/klaus58-icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon("assets/klaus58-icon.ico")
        .set("ProductName", "K.L.A.U.S. Sequencer 58")
        .set(
            "FileDescription",
            "K.L.A.U.S. Sequencer 58 – Ketten-Looper für Arpeggien und unabhängige Steps",
        )
        .set("LegalCopyright", "AGPL-3.0-or-later");
    if let Err(error) = resource.compile() {
        // Ohne Ressourcen-Compiler lieber eine EXE ohne Symbol als gar keine.
        println!("cargo:warning=Windows-Ressourcen nicht eingebettet: {error}");
    }
}
