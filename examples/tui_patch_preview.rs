//! Preview a proposed patch with the TUI's diff panels, without a terminal.
//!
//! This is the headless half of the interactive review
//! (`patch-ts patch --file <f> --old .. --new .. --tui`,
//! docs/patch-ts-v1.2.0.md BRS UC-1): it renders the exact same widget path
//! (`TuiApp::render_preview`) into an in-memory buffer and prints it, so you
//! can see what the accept/reject screen shows before wiring a TTY.
//!
//! Run with `cargo run --example tui_patch_preview`.

use patch_ts::tui::TuiApp;

fn main() -> anyhow::Result<()> {
    let original = "/// Adds one.\nfn add_one(x: u32) -> u32 {\n    x + 1\n}\n\nfn main() {\n    println!(\"{}\", add_one(2));\n}\n";
    let patched = "/// Adds one.\nfn add_one(x: u32) -> u32 {\n    x + 1\n}\n\nfn main() {\n    println!(\"{}\", add_one(41));\n}\n";

    let mut app = TuiApp::new(original.to_string(), patched.to_string(), "rs");
    let buffer = app.render_preview(60, 14)?;
    for y in 0..buffer.area.height {
        let mut line = String::new();
        for x in 0..buffer.area.width {
            line.push_str(buffer[(x, y)].symbol());
        }
        println!("{line}");
    }
    Ok(())
}
