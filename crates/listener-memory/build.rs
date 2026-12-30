use logos_zero::{Actualizing, Assembling, File, Module, Nexus, Potential};

fn main() {
    let root = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("manifest"));
    let modules = ["state", "operations", "state_v7", "state_v8"]
        .into_iter()
        .map(|stem| {
            let source =
                std::fs::read_to_string(root.join(format!("logos/{stem}.logos"))).expect("source");
            Module {
                stem: stem.to_owned(),
                file: Potential::<File>::from(source)
                    .actualize()
                    .expect("checked Logos"),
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
            std::fs::read_to_string(root.join(format!("src/generated/{}.rs", module.stem)))
                .expect("committed generation"),
        );
    }
}
