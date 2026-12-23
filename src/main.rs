use std::process::ExitCode;

use order_studio::fail::Res;
use order_studio::paths::Paths;
use order_studio::session::Session;
use order_studio::{mcp, store};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["mcp", ..] => mcp::serve(Paths::from_env()),
        // how Claude started the MCP server of the versions before 3.0
        [script, ..] if script.ends_with(".cjs") => mcp::serve(Paths::from_env()),
        ["seed-demo"] => seed(),
        ["import-ordio", folder] => import(folder),
        _ => Session::open(Paths::from_env()).and_then(order_studio::ui::window::run),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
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
