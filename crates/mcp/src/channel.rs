//! Canal entre `StoryCraft mcp` et l'app : une connexion locale par appel, une ligne JSON dans
//! chaque sens. L'app écrit son port et un jeton secret dans un fichier lisible par l'utilisateur seul.

use crate::server::{Caller, MAX_LINE, read_line};
use crate::tools::{Content, Reply};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::{BufReader, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::time::{Duration, Instant};
use storycraft_core::{store, tf, tr};

const CALL: Duration = Duration::from_secs(60);
const LAUNCH: Duration = Duration::from_secs(20);
fn busy() -> &'static str {
    tr("StoryCraft ne répond pas : une boîte de dialogue ou un geste est peut-être en cours dans l'app. La demande est abandonnée.")
}

#[derive(Serialize, Deserialize, Clone)]
struct Door {
    port: u16,
    token: String,
}

fn door_path() -> PathBuf {
    store::data_dir().join("agents.json")
}

fn read_door() -> Option<Door> {
    serde_json::from_slice(&std::fs::read(door_path()).ok()?).ok()
}

/// Appel reçu par l'app.
pub struct Request {
    pub tool: String,
    pub args: Value,
    deadline: Instant,
    reply: SyncSender<Result<Reply, String>>,
}

impl Request {
    /// L'agent n'attend plus : l'appel ne doit pas s'exécuter après coup.
    pub fn expired(&self) -> bool {
        Instant::now() >= self.deadline
    }
    pub fn answer(self, r: Result<Reply, String>) {
        let _ = self.reply.send(r);
    }
}

/// Côté app : reçoit les appels tant qu'elle est ouverte.
pub struct Listener {
    rx: Receiver<Request>,
    token: String,
}

impl Listener {
    /// `wake` est appelée à chaque appel reçu, depuis un autre thread.
    pub fn start(wake: impl Fn() + Send + Sync + 'static) -> Result<Self, String> {
        let err = |e: std::io::Error| e.to_string();
        let socket = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(err)?;
        let port = socket.local_addr().map_err(err)?.port();
        let mut raw = [0u8; 32];
        getrandom::fill(&mut raw).map_err(|e| e.to_string())?;
        let token = STANDARD.encode(raw);
        let door = serde_json::to_vec(&Door { port, token: token.clone() }).map_err(|e| e.to_string())?;
        write_private(&door_path(), &door).map_err(err)?;
        let (tx, rx) = channel();
        let wake = std::sync::Arc::new(wake);
        let secret = token.clone();
        std::thread::spawn(move || {
            for stream in socket.incoming().flatten() {
                let (tx, wake, secret) = (tx.clone(), wake.clone(), secret.clone());
                std::thread::spawn(move || serve(stream, &secret, &tx, &*wake));
            }
        });
        Ok(Listener { rx, token })
    }

    pub fn next(&self) -> Option<Request> {
        self.rx.try_recv().ok()
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        if read_door().is_some_and(|d| d.token == self.token) {
            let _ = std::fs::remove_file(door_path());
        }
    }
}

/// Écrit un fichier que seul l'utilisateur peut lire.
fn write_private(path: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(&tmp)?.write_all(data)?;
    std::fs::rename(&tmp, path)
}

fn serve(mut stream: TcpStream, secret: &str, tx: &Sender<Request>, wake: &(dyn Fn() + Send + Sync)) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let Ok(clone) = stream.try_clone() else { return };
    let mut r = BufReader::new(clone);
    let mut line = Vec::new();
    // Le jeton vient d'abord, seul : un inconnu ne fait rien lire de plus.
    let mut given = [0u8; 45];
    if std::io::Read::read_exact(&mut r, &mut given).is_err() || given[44] != b'\n' || &given[..44] != secret.as_bytes() {
        return;
    }
    if !matches!(read_line(&mut r, &mut line), Ok(true)) || line.len() > MAX_LINE {
        return;
    }
    let Ok(v) = serde_json::from_slice::<Value>(&line) else { return };
    let (reply, wait) = sync_channel(1);
    let req = Request { tool: v["tool"].as_str().unwrap_or_default().into(), args: v["args"].clone(), deadline: Instant::now() + CALL, reply };
    let res = match tx.send(req) {
        Ok(()) => {
            wake();
            wait.recv_timeout(CALL + Duration::from_secs(1)).unwrap_or_else(|_| Err(busy().into()))
        }
        Err(_) => Err(tr("StoryCraft se ferme.").into()),
    };
    let out = match res {
        Ok(reply) => json!({"ok": reply.into_iter().map(|c| match c {
            Content::Json(v) => json!({"json": v}),
            Content::Png(b) => json!({"png": STANDARD.encode(b)}),
        }).collect::<Vec<_>>()}),
        Err(e) => json!({"err": e}),
    };
    let _ = writeln!(stream, "{out}");
}

/// Côté agent : transmet les appels à l'app, qu'il ouvre au besoin.
pub struct Remote;

impl From<Remote> for Caller {
    fn from(_: Remote) -> Caller {
        Box::new(|tool, args| {
            let (stream, token) = match dial() {
                Some(s) => s,
                None => {
                    launch()?;
                    wait_for_app()?
                }
            };
            call(stream, &token, tool, args)
        })
    }
}

fn dial() -> Option<(TcpStream, String)> {
    let d = read_door()?;
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, d.port));
    Some((TcpStream::connect_timeout(&addr, Duration::from_secs(2)).ok()?, d.token))
}

fn wait_for_app() -> Result<(TcpStream, String), String> {
    let t = Instant::now();
    while t.elapsed() < LAUNCH {
        if let Some(s) = dial() {
            return Ok(s);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(tr("StoryCraft ne s'est pas ouvert. Demande à l'utilisateur de lancer l'app, puis réessaie.").into())
}

fn call(mut stream: TcpStream, token: &str, tool: &str, args: &Value) -> Result<Reply, String> {
    let lost = |_| tr("La connexion avec StoryCraft a été coupée : vérifie l'état du projet avec get_project avant de recommencer.").to_string();
    stream.set_read_timeout(Some(CALL + Duration::from_secs(5))).map_err(lost)?;
    write!(stream, "{token}\n{}\n", json!({"tool": tool, "args": args})).map_err(lost)?;
    let mut line = Vec::new();
    read_line(&mut BufReader::new(stream), &mut line).map_err(lost)?;
    let v: Value = serde_json::from_slice(&line).map_err(|_| lost(std::io::ErrorKind::InvalidData.into()))?;
    if let Some(e) = v["err"].as_str() {
        return Err(e.into());
    }
    let list = v["ok"].as_array().cloned().unwrap_or_default();
    Ok(list
        .into_iter()
        .map(|c| match c["png"].as_str().and_then(|s| STANDARD.decode(s).ok()) {
            Some(b) => Content::Png(b),
            None => Content::Json(c["json"].clone()),
        })
        .collect())
}

/// Ouvre l'app, détachée de l'agent.
fn launch() -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let bundle = exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app"));
    let mut cmd = match bundle {
        Some(app) if cfg!(target_os = "macos") && std::env::var_os("STORYCRAFT_HOME").is_none() => {
            let mut c = Command::new("/usr/bin/open");
            c.arg(app);
            c
        }
        _ => Command::new(&exe),
    };
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
    cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    cmd.spawn().map(|_| ()).map_err(|e| tf!("StoryCraft n'a pas pu s'ouvrir : {e}", e = e))
}
