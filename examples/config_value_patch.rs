//! Structural TOML value patching without line numbers: resolve a dotted path
//! (`package.version`) to its value node through the tree-sitter TOML grammar,
//! replace it, and verify the result still parses — the library twin of
//! `patch-ts patch --file Cargo.toml --symbol package.version --old .. --new ..`.
//!
//! Run with `cargo run --example config_value_patch`.

use patch_ts::ast::{
    ConfigSyntax, Language, TomlLanguage, find_config_value, unquote_config_string,
};

fn main() -> anyhow::Result<()> {
    let source =
        "[package]\nname = \"patch-ts\"\nversion = \"1.19.0\"\n\n[dependencies]\nserde = \"1.0\"\n";

    let mut lang = TomlLanguage::new();
    let parsed = lang.parse(source);
    let m = find_config_value(&parsed, "package.version", ConfigSyntax::Toml)
        .ok_or_else(|| anyhow::anyhow!("path package.version not found"))?;

    let node_text = &source[m.start_byte..m.end_byte];
    println!("resolved value node: {node_text}");
    let current = if m.is_string {
        unquote_config_string(node_text)
    } else {
        node_text
    };
    println!("current value: {current}");

    // Replace the value node; string values keep their quote character.
    let replacement = format!("{}2.0.0{}", m.quote, m.quote);
    let mut patched = source.to_string();
    patched.replace_range(m.start_byte..m.end_byte, &replacement);

    let check = lang.parse(&patched);
    if !lang.is_valid(&check) {
        anyhow::bail!("patch would produce invalid TOML; refusing");
    }
    println!("patched:\n{patched}");
    Ok(())
}
