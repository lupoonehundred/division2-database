mod docx;
mod extra;
mod import;
mod research;
mod web;

use anyhow::{bail, Result};
use std::path::PathBuf;

const DB: &str = "d2.db";
const DEFAULT_XLSX: &str = "resources/Division 2 Gear Spreadsheet.xlsx";

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("import") => {
            let xlsx = args.get(1).map(String::as_str).unwrap_or(DEFAULT_XLSX);
            import::run(&PathBuf::from(xlsx), &PathBuf::from(DB))
        }
        Some("serve") | None => {
            let port: u16 = args.get(1).and_then(|p| p.parse().ok()).unwrap_or(3000);
            web::serve(&PathBuf::from(DB), port).await
        }
        Some("export") => {
            let out = args.get(1).map(String::as_str).unwrap_or("dist");
            web::export(&PathBuf::from(DB), &PathBuf::from(out)).await
        }
        Some(other) => bail!("unknown command '{other}'. Use: import [xlsx] | serve [port] | export [dir]"),
    }
}
