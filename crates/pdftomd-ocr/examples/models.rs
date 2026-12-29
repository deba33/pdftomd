//! Development tool.
//!   cargo run -p pdftomd-ocr --example models -- download [text|layout|math]...
//!   cargo run -p pdftomd-ocr --example models -- inspect
//! Uses PDFTOMD_MODELS_DIR when set.
use std::sync::atomic::AtomicBool;

use pdftomd_ocr::catalog::{PACKS, Pack, models_dir};

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = models_dir();
    println!("models: {}", dir.display());
    match args.first().map(String::as_str) {
        Some("download") => {
            for name in &args[1..] {
                // Pack names as in the Pack enum, any case: text, layout, latin, eslav, …
                let pack = Pack::ALL
                    .into_iter()
                    .find(|p| format!("{p:?}").eq_ignore_ascii_case(name))
                    .ok_or_else(|| anyhow::anyhow!("unknown pack {name}"))?;
                let cancel = AtomicBool::new(false);
                let mut last = 0;
                pdftomd_ocr::download::download_pack(&dir, pack, &cancel, |p| {
                    let pct = p.downloaded * 100 / p.total.max(1);
                    if pct >= last + 10 {
                        last = pct;
                        println!("  {:?} {pct}%", p.pack);
                    }
                })?;
                println!("{name}: installed");
            }
        }
        Some("inspect") => {
            for info in PACKS {
                for f in info.files.iter().filter(|f| f.path.ends_with(".onnx")) {
                    let path = dir.join(f.path);
                    if !path.exists() {
                        continue;
                    }
                    let session = pdftomd_ocr::session::load(&path)?;
                    println!("{}", f.path);
                    for i in session.inputs() {
                        println!("  in  {} {:?}", i.name(), i.dtype());
                    }
                    for o in session.outputs() {
                        println!("  out {} {:?}", o.name(), o.dtype());
                    }
                }
            }
        }
        _ => println!("usage: models download <pack>... | inspect"),
    }
    Ok(())
}
