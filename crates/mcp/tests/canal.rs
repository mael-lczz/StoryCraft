//! Le canal entre `StoryCraft mcp` et l'app. Seul dans son binaire : il change l'environnement.

use serde_json::{Value, json};
use storycraft_mcp::{Server, Session, channel, tools};

fn try_call(s: &mut Server, name: &str, args: Value) -> Result<Value, String> {
    let r = s.message(json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}})).unwrap();
    let c = &r["result"]["content"][0];
    if r["result"]["isError"] == json!(true) {
        return Err(c["text"].as_str().unwrap().into());
    }
    Ok(if c["type"] == "image" { c["data"].clone() } else { serde_json::from_str(c["text"].as_str().unwrap()).unwrap() })
}
fn call(s: &mut Server, name: &str, args: Value) -> Value {
    try_call(s, name, args).unwrap()
}

#[test]
fn canal_local() {
    let d = std::env::temp_dir().join(format!("storycraft-canal-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    // SAFETY: seul test de ce binaire, aucun autre thread ne lit l'environnement.
    unsafe { std::env::set_var("STORYCRAFT_HOME", &d) };
    let listener = channel::Listener::start(|| {}).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(d.join("agents.json")).unwrap().permissions().mode() & 0o777, 0o600);
    }
    let app = std::thread::spawn(move || {
        let mut s = Session::default();
        let mut n = 0;
        while n < 3 {
            match listener.next() {
                Some(r) => {
                    let res = tools::call(&mut s, &r.tool, &r.args);
                    r.answer(res);
                    n += 1;
                }
                None => std::thread::sleep(std::time::Duration::from_millis(5)),
            }
        }
    });
    let mut s = Server::new(channel::Remote.into());
    // Un jeton faux n'obtient rien.
    let door: Value = serde_json::from_slice(&std::fs::read(d.join("agents.json")).unwrap()).unwrap();
    let mut bad = std::net::TcpStream::connect(("127.0.0.1", door["port"].as_u64().unwrap() as u16)).unwrap();
    use std::io::{Read, Write};
    write!(bad, "{}\n{{\"tool\":\"get_project\",\"args\":{{}}}}\n", "x".repeat(44)).unwrap();
    let mut got = Vec::new();
    let _ = bad.read_to_end(&mut got);
    assert!(got.is_empty());
    assert_eq!(call(&mut s, "new_project", json!({"title": "Canal"}))["title"], "Canal");
    assert!(call(&mut s, "render", json!({})).as_str().unwrap().starts_with("iVBOR"));
    assert!(try_call(&mut s, "set_layout", json!({"per_page": 3})).unwrap_err().contains("per_page"));
    app.join().unwrap();
    assert!(!d.join("agents.json").exists(), "l'app fermée retire son adresse");
    std::fs::remove_dir_all(d).unwrap();
}
