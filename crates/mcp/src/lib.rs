//! Serveur MCP de StoryCraft : les agents IA pilotent l'app ouverte.
//!
//! L'agent lance `StoryCraft mcp` et lui parle en JSON-RPC sur l'entrée et la sortie standard
//! (`server`). Chaque appel d'outil part vers l'app par un canal local (`channel`) ; l'app est
//! ouverte au premier appel. `connect` inscrit ce serveur dans la configuration des agents.

pub mod channel;
pub mod connect;
pub mod host;
mod server;
pub mod tools;

pub use host::{Host, Session};
pub use server::{Server, guard};
pub use tools::{Content, Reply};

use std::process::ExitCode;
use storycraft_core::{i18n, store, tf, tr};

/// `StoryCraft mcp [install|remove|status]` ; les noms français d'origine restent acceptés.
pub fn cli(args: &[String]) -> ExitCode {
    i18n::set_ui(store::Settings::load().ui_lang());
    let res = match args.first().map(String::as_str) {
        None => Server::new(channel::Remote.into()).serve(std::io::stdin().lock(), std::io::stdout().lock()).map_err(|e| e.to_string()),
        Some("--headless" | "--sans-fenetre") => {
            let mut s = Session::default();
            Server::new(Box::new(move |name: &str, args: &serde_json::Value| tools::call(&mut s, name, args)))
                .serve(std::io::stdin().lock(), std::io::stdout().lock())
                .map_err(|e| e.to_string())
        }
        Some("install" | "installer") => connect::exe().and_then(|exe| report(|a| if a.detected() { Some(a.connect(&exe).map(|()| tr("connecté"))) } else { None })),
        Some("remove" | "retirer") => report(|a| a.command().map(|_| a.disconnect().map(|()| tr("retiré")))),
        Some("status" | "etat") => report(|a| {
            Some(Ok(match (a.detected(), a.command()) {
                (_, Some(_)) => tr("connecté"),
                (true, None) => tr("détecté, pas connecté"),
                _ => tr("absent"),
            }))
        }),
        Some(x) => Err(tf!("« {x} » inconnu. Usage : StoryCraft mcp [install|remove|status|--headless]", x = x)),
    };
    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("StoryCraft : {e}");
            ExitCode::FAILURE
        }
    }
}

fn report(f: impl Fn(&connect::Agent) -> Option<Result<&'static str, String>>) -> Result<(), String> {
    let mut failed = false;
    for a in connect::agents() {
        match f(&a) {
            None => {}
            Some(Ok(t)) => println!("{} : {t}", a.name),
            Some(Err(e)) => {
                failed = true;
                eprintln!("{} : {e}", a.name);
            }
        }
    }
    if failed { Err(tr("certains agents n'ont pas pu être configurés.").into()) } else { Ok(()) }
}
