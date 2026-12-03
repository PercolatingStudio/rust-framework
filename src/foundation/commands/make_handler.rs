use std::io::{self, ErrorKind, Write};
use std::path::Path;

use cap_std::ambient_authority;
use cap_std::fs::{Dir, OpenOptions};

use crate::console::{Console, clap};
use crate::str::Str;
use crate::{ErrorContext as _, Result};

const HANDLERS: &str = "src/http/handlers";
const STUB: &str = r#"pub async fn index() -> &'static str {
    "Hello, world!"
}
"#;

/// Create an HTTP handler module.
#[derive(clap::Parser)]
#[command(name = "make:handler")]
pub(super) struct MakeHandler {
    /// The handler module name, such as `BlogPosts` or `blog_posts`.
    #[arg(value_parser = module_name)]
    name: String,
}

#[crate::console::command]
impl MakeHandler {
    async fn handle(self, console: &mut Console) -> Result<()> {
        let name = self.name;
        let path = format!("{HANDLERS}/{name}.rs");
        write_handler(&crate::config().app.base_path, &name).with_context(|| format!("failed to write `{path}`"))?;
        console.success(format!("Handler created at `{path}`."));
        console.info(format!(
            "Declare `pub mod {name};` in your handlers module (usually `{HANDLERS}/mod.rs`)."
        ));
        Ok(())
    }
}

fn module_name(value: &str) -> std::result::Result<String, &'static str> {
    if !value.starts_with(|c: char| c.is_ascii_alphabetic())
        || !value.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err("a handler name must start with a letter and contain only ASCII letters, digits, or underscores");
    }

    let name = value.snake();
    // Rust 2024 strict and reserved keywords that can result from `snake`.
    const KEYWORDS: &[&str] = &[
        "abstract", "as", "async", "await", "become", "box", "break", "const", "continue", "crate", "do", "dyn",
        "else", "enum", "extern", "false", "final", "fn", "for", "gen", "if", "impl", "in", "let", "loop", "macro",
        "match", "mod", "move", "mut", "override", "priv", "pub", "ref", "return", "self", "static", "struct", "super",
        "trait", "true", "try", "type", "typeof", "unsafe", "unsized", "use", "virtual", "where", "while", "yield",
    ];
    if KEYWORDS.contains(&name.as_str()) {
        return Err("a handler name cannot be a Rust keyword");
    }
    Ok(name)
}

fn write_handler(base_path: &Path, name: &str) -> io::Result<()> {
    let root = Dir::open_ambient_dir(base_path, ambient_authority())?;
    root.create_dir_all(HANDLERS)?;
    let handlers = root.open_dir(HANDLERS)?;

    // Rust also looks for a module at `<name>/mod.rs` and rejects having both forms.
    let module = format!("{name}/mod.rs");
    match handlers.symlink_metadata(&module) {
        Ok(_) => {
            return Err(io::Error::new(
                ErrorKind::AlreadyExists,
                format!("module `{module}` already exists"),
            ));
        }
        Err(error) if matches!(error.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) => {}
        Err(error) => return Err(error),
    }

    let path = format!("{name}.rs");
    let mut file = handlers.open_with(&path, OpenOptions::new().write(true).create_new(true))?;
    if let Err(error) = file.write_all(STUB.as_bytes()) {
        drop(file);
        let _ = handlers.remove_file(&path);
        return Err(error);
    }
    Ok(())
}
