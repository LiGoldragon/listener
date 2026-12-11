use ethos_zero::{Actualizing, File, Generating, Potential};
fn main() {
    let root = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("manifest"));
    for (source, name) in [
        ("state", "state"),
        ("previous", "previous"),
        ("previous-1-2", "previous_1_2"),
        ("operations", "operations"),
    ] {
        let source =
            std::fs::read_to_string(root.join(format!("ethos/{source}.ethos"))).expect("source");
        let file = Potential::<File>::from(source)
            .actualize()
            .expect("checked Ethos");
        let generated = file.generate().expect("generated contract");
        assert_eq!(
            generated,
            std::fs::read_to_string(root.join(format!("src/generated/{name}.rs")))
                .expect("committed generation")
        );
    }
}
