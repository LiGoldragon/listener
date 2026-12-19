use ethos_zero::{Actualizing, Assembling, File, Module, Nexus, Potential};

fn main() {
    let root = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("manifest"));
    let modules = [
        "state",
        "previous",
        "previous-1-2",
        "previous-1-3",
        "previous-1-4",
        "previous-1-5",
        "operations",
    ]
    .into_iter()
    .map(|file| {
        let source =
            std::fs::read_to_string(root.join(format!("ethos/{file}.ethos"))).expect("source");
        Module {
            // The name a module is imported by, as a namespace.
            stem: file.replace('-', "_"),
            file: Potential::<File>::from(source)
                .actualize()
                .expect("checked Ethos"),
        }
    })
    .collect();
    let nexus = Nexus {
        modules,
        beside: Vec::new(),
    };
    for module in nexus.assemble().expect("generated store contracts") {
        for edge in module.handwritten {
            println!(
                "cargo:warning={} names hand-written {}:{}, which must bear its digest by hand",
                module.stem, edge.namespace, edge.name
            );
        }
        assert_eq!(
            module.rust,
            std::fs::read_to_string(root.join(format!("src/generated/{}.rs", module.stem)))
                .expect("committed generation"),
        );
    }
}
