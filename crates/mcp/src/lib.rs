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

/// `StoryCraft mcp [installer|retirer|etat]`.
pub fn cli(args: &[String]) -> ExitCode {
    let res = match args.first().map(String::as_str) {
        None => Server::new(channel::Remote.into()).serve(std::io::stdin().lock(), std::io::stdout().lock()).map_err(|e| e.to_string()),
        Some("--sans-fenetre") => {
            let mut s = Session::default();
            Server::new(Box::new(move |name: &str, args: &serde_json::Value| tools::call(&mut s, name, args)))
                .serve(std::io::stdin().lock(), std::io::stdout().lock())
                .map_err(|e| e.to_string())
        }
        Some("installer") => connect::exe().and_then(|exe| report(|a| if a.detected() { Some(a.connect(&exe).map(|()| "connecté")) } else { None })),
        Some("retirer") => report(|a| a.command().map(|_| a.disconnect().map(|()| "retiré"))),
        Some("etat") => report(|a| {
            Some(Ok(match (a.detected(), a.command()) {
                (_, Some(_)) => "connecté",
                (true, None) => "détecté, pas connecté",
                _ => "absent",
            }))
        }),
        Some(x) => Err(format!("« {x} » inconnu. Usage : StoryCraft mcp [installer|retirer|etat|--sans-fenetre]")),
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
    if failed { Err("certains agents n'ont pas pu être configurés.".into()) } else { Ok(()) }
}
