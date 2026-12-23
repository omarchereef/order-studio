// no console window behind the app (Claude talks to `mcp` through pipes, which need none)
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
use std::process::ExitCode;

use order_studio::fail::Res;
use order_studio::paths::Paths;
use order_studio::session::Session;
use order_studio::{instance, mcp, store};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["mcp", ..] => mcp::serve(Paths::from_env()),
        // how Claude started the MCP server of the versions before 3.0
        [script, ..] if script.ends_with(".cjs") => mcp::serve(Paths::from_env()),
        ["seed-demo"] => seed(),
        ["import-ordio", folder] => import(folder),
        _ => open(),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

/// Open the window, or show the one that is already open.
fn open() -> Res<()> {
    let paths = Paths::from_env();
    let result = instance::first(&paths).and_then(|first| match first {
        Some(asked) => order_studio::ui::window::run(Session::open(paths)?, asked),
        None => Ok(()),
    });
    if let Err(e) = &result {
        rfd::MessageDialog::new().set_level(rfd::MessageLevel::Error).set_title("Order Studio could not start").set_description(e.to_string()).show();
    }
    result
}

fn seed() -> Res<()> {
    let session = Session::open(Paths::from_env())?;
    let done = session.write(store::seed::run)?;
    println!("{}", if done { "Demo data added" } else { "The database already has data: nothing was added" });
    Ok(())
}

fn import(folder: &str) -> Res<()> {
    let mut session = Session::open(Paths::from_env())?;
    let (projects, files) = store::import::run(&mut session.db, &session.paths, folder)?;
    println!("Imported {projects} projects and {files} files");
    Ok(())
}
