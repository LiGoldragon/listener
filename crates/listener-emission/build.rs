use ethos_zero::{Actualizing, File, Generating, Potential};
fn main() {
    let root = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("manifest"));
    for name in ["emission", "programs", "words"] {
        let source =
            std::fs::read_to_string(root.join(format!("ethos/{name}.ethos"))).expect("source");
        let file = Potential::<File>::from(source)
            .actualize()
            .expect("checked Ethos");
        assert_eq!(
            file.generate().expect("generated contract").rust,
            std::fs::read_to_string(root.join(format!("src/generated/{name}.rs")))
                .expect("committed generation")
        );
    }
}
