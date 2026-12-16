use ethos_zero::{Actualizing, Assembling, File, Module, Nexus, Potential};

fn main() {
    let root = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("manifest"));
    let modules = [
        "state",
        "previous",
        "previous-1-2",
        "previous-1-3",
        "operations",
    ]
    .into_iter()
    .map(|stem| {
        let source =
            std::fs::read_to_string(root.join(format!("ethos/{stem}.ethos"))).expect("source");
        Module {
            stem: stem.into(),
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
        for edge in module.omitted {
            println!(
                "cargo:warning={} omits digest for {}:{}",
                module.stem, edge.namespace, edge.name
            );
        }
        assert_eq!(
            module.rust,
            std::fs::read_to_string(root.join(format!(
                "src/generated/{}.rs",
                module.stem.replace('-', "_")
            )))
            .expect("committed generation"),
        );
    }
}
