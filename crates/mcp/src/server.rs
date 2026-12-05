//! Protocole MCP sur l'entrée et la sortie standard : JSON-RPC 2.0, un message par ligne.
//!
//! Adapté de VectorCraft, `crates/mcp/src/server.rs` (© les auteurs de VectorCraft, MIT OR
//! Apache-2.0) : enveloppe JSON-RPC, lecture bornée des lignes, isolement des paniques.

use crate::tools::{self, Content, Reply};
use base64::Engine;
use serde_json::{Value, json};
use storycraft_core::{tf, tr};
use std::io::{BufRead, Write};

const VERSIONS: [&str; 4] = ["2025-06-18", "2025-11-25", "2025-03-26", "2024-11-05"];
const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
/// Une image jointe en base64 doit tenir dans une ligne.
pub const MAX_LINE: usize = 96 << 20;

fn instructions() -> &'static str {
    tr("StoryCraft est une app de bureau de storyboard : des plans (cases dessinées et champs) rangés sur des pages (A4, A3, US Letter ou écran 16:9), exportables en PDF, en images, en liste de plans CSV ou en timeline pour DaVinci Resolve. \
Les outils agissent en direct dans l'app, sous les yeux de l'utilisateur ; elle s'ouvre au premier appel. \
Plusieurs projets peuvent y être ouverts dans des onglets : les outils agissent sur celui affiché. \
Démarche conseillée : get_project ou new_project ; add_shots avec tous les plans d'un coup (durée, champs, séquence) ; list_presets puis draw pour composer chaque case avec des personnages, flèches et décors ; render pour vérifier le résultat, check_project pour relever les oublis ; save_project et export_pdf si l'utilisateur le demande. \
Dans une case, x va de 0 à 1600 vers la droite et y de 0 à frame_height (donné par get_project, 900 en 16:9) vers le bas. \
Un plan se désigne par shot_id (stable), pas par son numéro affiché. \
Un décor ou un personnage commun à plusieurs plans se dessine une fois dans un gabarit (add_master, puis draw et apply_master) ; floor_plan donne la vue de dessus d'une séquence. \
Le projet peut contenir du travail de l'utilisateur : ne supprime et n'écrase que ce qui est demandé.")
}

/// Exécute un appel d'outil.
pub type Caller = Box<dyn FnMut(&str, &Value) -> Result<Reply, String>>;

pub struct Server {
    call: Caller,
}

fn response(id: Value, result: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": result})
}
fn error(id: Value, code: i64, message: impl Into<String>) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message.into()}})
}

/// Lit une ligne dans `buf`, sans garder plus de `MAX_LINE` + 1 octets ; `false` en fin de flux.
pub fn read_line(r: &mut impl BufRead, buf: &mut Vec<u8>) -> std::io::Result<bool> {
    buf.clear();
    let mut any = false;
    loop {
        let chunk = r.fill_buf()?;
        if chunk.is_empty() {
            return Ok(any);
        }
        any = true;
        let end = chunk.iter().position(|b| *b == b'\n');
        let n = end.unwrap_or(chunk.len());
        let room = (MAX_LINE + 1).saturating_sub(buf.len());
        buf.extend_from_slice(&chunk[..n.min(room)]);
        r.consume(n + end.is_some() as usize);
        if end.is_some() {
            return Ok(true);
        }
    }
}

/// Exécute `f` ; une panique (donc un bug) devient une erreur, le programme continue.
pub fn guard<T>(f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| Err(tr("erreur interne de StoryCraft").into()))
}

impl Server {
    pub fn new(call: Caller) -> Self {
        Server { call }
    }

    pub fn serve(&mut self, mut input: impl BufRead, mut output: impl Write) -> std::io::Result<()> {
        let mut buf = Vec::new();
        while read_line(&mut input, &mut buf)? {
            if buf.iter().all(u8::is_ascii_whitespace) {
                continue;
            }
            let reply = if buf.len() > MAX_LINE {
                Some(error(Value::Null, INVALID_REQUEST, tr("message trop long")))
            } else {
                match serde_json::from_slice(&buf) {
                    Ok(v) => self.message(v),
                    Err(e) => Some(error(Value::Null, PARSE_ERROR, e.to_string())),
                }
            };
            if let Some(r) = reply {
                writeln!(output, "{r}")?;
                output.flush()?;
            }
        }
        Ok(())
    }

    /// Les lots ne font plus partie du protocole, mais d'anciens clients en envoient.
    pub fn message(&mut self, v: Value) -> Option<Value> {
        match v {
            Value::Array(list) if list.is_empty() || list.len() > 64 => Some(error(Value::Null, INVALID_REQUEST, tr("lot vide ou trop long"))),
            Value::Array(list) => {
                let out: Vec<Value> = list.into_iter().filter_map(|m| self.handle(m)).collect();
                (!out.is_empty()).then_some(Value::Array(out))
            }
            m => self.handle(m),
        }
    }

    fn handle(&mut self, msg: Value) -> Option<Value> {
        let Some(o) = msg.as_object() else { return Some(error(Value::Null, INVALID_REQUEST, tr("objet attendu"))) };
        let id = o.get("id").cloned();
        let Some(method) = o.get("method").and_then(Value::as_str) else {
            // Réponse à une requête du serveur (il n'en envoie pas).
            if o.contains_key("result") || o.contains_key("error") {
                return None;
            }
            return Some(error(id.unwrap_or(Value::Null), INVALID_REQUEST, tr("« method » manquant")));
        };
        // Notification : rien à faire, rien à répondre.
        let id = id?;
        if o.get("jsonrpc").and_then(Value::as_str) != Some("2.0") || !(id.is_string() || id.is_number()) {
            return Some(error(Value::Null, INVALID_REQUEST, tr("requête JSON-RPC 2.0 attendue")));
        }
        let params = o.get("params").unwrap_or(&Value::Null);
        Some(match self.request(method, params) {
            Ok(r) => response(id, r),
            Err((code, m)) => error(id, code, m),
        })
    }

    fn request(&mut self, method: &str, params: &Value) -> Result<Value, (i64, String)> {
        match method {
            "initialize" => {
                let asked = params["protocolVersion"].as_str().unwrap_or_default();
                let version = VERSIONS.into_iter().find(|v| *v == asked).unwrap_or(VERSIONS[0]);
                Ok(json!({
                    "protocolVersion": version,
                    "capabilities": {"tools": {}},
                    "serverInfo": {"name": "storycraft", "title": "StoryCraft", "version": env!("CARGO_PKG_VERSION")},
                    "instructions": instructions(),
                }))
            }
            "ping" => Ok(json!({})),
            "tools/list" => Ok(json!({"tools": tools::definitions()})),
            "tools/call" => {
                let name = params["name"].as_str().ok_or((INVALID_PARAMS, tr("« name » manquant").to_string()))?;
                let defs = tools::definitions();
                if !defs.as_array().is_some_and(|d| d.iter().any(|t| t["name"] == name)) {
                    return Err((INVALID_PARAMS, tf!("Outil inconnu : {nom}", nom = name)));
                }
                let args = match &params["arguments"] {
                    Value::Null => json!({}),
                    v @ Value::Object(_) => v.clone(),
                    _ => return Err((INVALID_PARAMS, tr("« arguments » doit être un objet").into())),
                };
                Ok(match guard(|| (self.call)(name, &args)) {
                    Ok(reply) => json!({"content": reply.iter().map(content).collect::<Vec<_>>(), "isError": false}),
                    Err(e) => json!({"content": [{"type": "text", "text": e}], "isError": true}),
                })
            }
            _ => Err((METHOD_NOT_FOUND, tf!("méthode inconnue : {nom}", nom = method))),
        }
    }
}

fn content(c: &Content) -> Value {
    match c {
        Content::Json(v) => json!({"type": "text", "text": v.to_string()}),
        Content::Png(b) => json!({"type": "image", "mimeType": "image/png", "data": base64::engine::general_purpose::STANDARD.encode(b)}),
    }
}
