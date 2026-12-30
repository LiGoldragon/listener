use logos_zero::{Actualizing, Assembling, File, Module, Nexus, Potential};

/// `defaults.datom`, in the order of its parts.
#[derive(datom_codec::Datomizable, datom_codec::Compositional)]
struct Defaults {
    continuity: Continuity,
    hearing_rules: HearingRules,
    waiting_sound: WaitingSound,
}
#[derive(datom_codec::Datomizable, datom_codec::Compositional)]
struct Continuity {
    piece_limit: Option<i64>,
    long_notice: Option<i64>,
    session_length: Option<i64>,
}
#[derive(datom_codec::Datomizable, datom_codec::Compositional)]
struct HearingRules {
    pause_search: i64,
    pause_length: i64,
    loudness: i64,
    audible_time: i64,
    broken_answer: Vec<AnswerFlaw>,
}
#[derive(Debug, datom_codec::Datomizable, datom_codec::Compositional)]
enum AnswerFlaw {
    EmptyPiece,
    RepeatedPhrase,
}
#[derive(datom_codec::Datomizable, datom_codec::Compositional)]
struct WaitingSound {
    notice_bytes: i64,
    held_bytes: i64,
}

impl Defaults {
    fn read(text: &str) -> Self {
        use datom_codec::{Actualizing, Budget, Potential};
        let mut budget = Budget {
            remaining: text.len() as _,
            reader: protos::ReaderBudget::try_from(text.len()).expect("a text's length"),
            depth: 0,
            maximum_depth: text.len() as _,
        };
        Potential::from(text)
            .actualize(&mut budget)
            .unwrap_or_else(|error| panic!("defaults.datom: {error:?}"))
    }

    fn rust(&self) -> String {
        let seconds = |time: Option<i64>| match time {
            Some(time) => format!("Some(Seconds({time}))"),
            None => "None".to_owned(),
        };
        let flaws: String = (self.hearing_rules.broken_answer.iter())
            .map(|flaw| format!("AnswerFlaw::{flaw:?},"))
            .collect();
        format!(
            "pub(super) fn continuity() -> Continuity {{ Continuity {{ piece_limit: PieceLimit({}), long_notice: LongNotice({}), session_length: SessionLength({}) }} }}
pub(super) fn hearing_rules() -> HearingRules {{ HearingRules {{ pause_search: PauseSearch(Seconds({})), pause_length: PauseLength(Milliseconds({})), loudness: Loudness({}), audible_time: AudibleTime(Milliseconds({})), broken_answer: BrokenAnswer(vec![{flaws}]) }} }}
pub(super) fn waiting_sound() -> WaitingSound {{ WaitingSound {{ notice_bytes: NoticeBytes({}), held_bytes: HeldBytes({}) }} }}
",
            seconds(self.continuity.piece_limit),
            seconds(self.continuity.long_notice),
            seconds(self.continuity.session_length),
            self.hearing_rules.pause_search,
            self.hearing_rules.pause_length,
            self.hearing_rules.loudness,
            self.hearing_rules.audible_time,
            self.waiting_sound.notice_bytes,
            self.waiting_sound.held_bytes,
        )
    }
}

fn main() {
    let root = std::path::PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").expect("manifest"));
    let defaults = std::fs::read_to_string(root.join("defaults.datom")).expect("defaults");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").expect("output directory"));
    std::fs::write(out.join("defaults.rs"), Defaults::read(&defaults).rust())
        .expect("the starting values");
    let modules = ["state", "operations", "state_v7", "state_v8", "state_v9"]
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
