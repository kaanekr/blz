//! scripts/ altındaki Node araçlarının karşılığı: her betik bir alt komut.
mod archive;
mod augment_audit;
mod check_pairs;
mod combat;
mod crosscheck;
mod data_update;
mod duel;
mod extra;
mod http;
mod offline;
mod paired;
mod preview;
mod sync;
mod ten;
mod ultimate;
mod util;

use std::process::ExitCode;
use util::{Args, Outcome};

type Command = fn(&Args) -> Outcome;

const COMMANDS: &[(&str, &str, Command)] = &[
    ("data-update", "Riot verisinden data/*.json üretir [--from DİZİN]", data_update::run),
    ("audit", "OP.GG verisiyle toplu eklenti denetimi [--no-fetch]", augment_audit::run),
    (
        "paired-audit",
        "Eşleştirilmiş senaryolar [--pilot] [--final|--after] [--fresh] [--drift ÖNCEKİ.jsonl]",
        paired::run,
    ),
    (
        "check-pairs",
        "Eşleştirilmiş kayıtların bağımsız okuyucusu [--pilot] [--final]",
        check_pairs::run,
    ),
    (
        "extra-validation",
        "Dört kart, eşya istatistikleri, mana ve ulti kontrolleri",
        extra::run,
    ),
    (
        "offline-audit",
        "17.300 senaryolu test [--pilot] [--compare ÖNCEKİ.json]",
        offline::run,
    ),
    (
        "audit-crosscheck",
        "offline-audit çıktısının çapraz kontrolü [--compare ÖNCEKİ.json]",
        crosscheck::run,
    ),
    ("audit-ten", "10 şampiyonluk sabit V5 örneği [--report]", ten::run),
    ("audit-combat", "Bütün şampiyon/dizilim/aşama V5 puan denetimi", combat::run),
    ("combat-preview", "dist/Prizmatikler-v6.html [--champ ANAHTAR]...", preview::run),
    ("archive-crosscheck", "<girdi.json> yerel PlayARAM dışa aktarımı", archive::run),
    ("duel-data", "[meraki_champions.json] -> data/duel.json", duel::run),
    (
        "ultimate-data",
        "[meraki_champions.json] -> data/ultimateProfiles.json",
        ultimate::run,
    ),
    (
        "sync-live-v5",
        "Yerel samata-v5 verisini data/ altına aktarır [--src DİZİN]",
        sync::run,
    ),
];

fn main() -> ExitCode {
    let mut raw = std::env::args().skip(1);
    let name = raw.next().unwrap_or_default();
    let Some((_, _, command)) = COMMANDS.iter().find(|(n, _, _)| *n == name) else {
        eprintln!("Kullanım: blz-tools <komut> [seçenekler] [--root DEPO_KÖKÜ]\n");
        for (name, help, _) in COMMANDS {
            eprintln!("  {name:<20}{help}");
        }
        return ExitCode::from(2);
    };
    match command(&Args::new(raw.collect())) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
