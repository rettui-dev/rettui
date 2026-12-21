//! `cargo run --locked -- <folder of .sublime-syntax files> <output file>`
use std::path::PathBuf;

use syntect::dumps::dump_to_file;
use syntect::parsing::{SyntaxDefinition, SyntaxSetBuilder};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let (Some(dir), Some(out)) = (args.next(), args.next()) else {
        return Err("usage: syntaxes-gen <folder> <output>".into());
    };
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "sublime-syntax"))
        .collect();
    // A fixed order, so the same files make the same dump.
    files.sort();
    let mut builder = SyntaxSetBuilder::new();
    for file in &files {
        builder.add(SyntaxDefinition::load_from_str(&std::fs::read_to_string(file)?, true, None)?);
    }
    dump_to_file(&builder.build(), out)?;
    Ok(())
}
