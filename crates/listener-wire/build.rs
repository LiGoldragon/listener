use ethos_zero::{Actualizing, File, Generating, Potential};
fn main() {
    let root = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("manifest"));
    for (source, committed) in [("public-call", "public_call"), ("meta-call", "meta_call")] {
        let source =
            std::fs::read_to_string(root.join(format!("ethos/{source}.ethos"))).expect("source");
        let file = Potential::<File>::from(source)
            .actualize()
            .expect("checked Ethos");
        let generated = file.generate().expect("generated contract");
        assert_eq!(
            generated.rust,
            std::fs::read_to_string(root.join(format!("src/{committed}.rs")))
                .expect("committed generation")
        );
    }
}
