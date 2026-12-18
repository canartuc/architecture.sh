// One private, short-lived socket per attempt. Identity never comes from tool arguments.
use crate::{model::*, state::*, store::*};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    os::unix::net::{UnixListener, UnixStream},
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

pub struct Endpoint {
    _temp: tempfile::TempDir,
    pub path: PathBuf,
    stop: std::sync::mpsc::Sender<()>,
    handle: Option<thread::JoinHandle<()>>,
}
impl Drop for Endpoint {
    fn drop(&mut self) {
        self.shutdown();
    }
}
impl Endpoint {
    pub fn shutdown(&mut self) {
        if let Some(h) = self.handle.take() {
            let _ = self.stop.send(());
            let _ = UnixStream::connect(&self.path);
            // Withdraw the address before waiting for the listener to finish.
            let _ = std::fs::remove_file(&self.path);
            let _ = h.join();
        }
    }
}
pub fn directory(run: &Run, who: &str) -> Value {
    let mut list = vec![];
    for j in &run.plan.proposal.jobs {
        if run.plan.route(who, &j.id) {
            list.push(json!({"id":j.id,"role":j.role,"part":j.part,"cli":j.cli}));
        }
    }
    for k in [LEAD, HUMAN] {
        if run.plan.route(who, k) {
            list.push(json!({"id":k,"role":k}));
        }
    }
    json!(list)
}
fn call(r: &mut Run, who: &str, tool: &str, args: Value) -> Result<Value> {
    ensure!(
        r.approved() && matches!(r.tasks[who].status, Status::Running | Status::Waiting),
        "Expired transport"
    );
    ensure!(
        args.is_object() && args.get("sender").is_none() && args.get("feature").is_none(),
        "Invalid identity"
    );
    let number = || args["id"].as_u64().context("Missing message ID");
    Ok(match tool {
        "directory" => directory(r, who),
        "inbox" => json!(r.inbox(who)),
        "send" | "reply" => {
            let req: Send = serde_json::from_value(args.clone())?;
            ensure!((tool == "reply") == (req.reply_to > 0), "Check reply_to");
            json!({"id":r.send(who,req)?})
        }
        "acknowledge" => {
            r.ack(who, &[number()?]);
            json!(true)
        }
        "resolve" => {
            r.resolve(who, number()?)?;
            json!(true)
        }
        "escalate" => {
            let mid = number()?;
            ensure!(
                r.messages
                    .iter()
                    .any(|m| m.id == mid && (m.from == who || m.request.to == who)),
                "Not your thread"
            );
            r.escalate(mid);
            json!(true)
        }
        _ => bail!("Unknown tool"),
    })
}
fn dispatch(db: &mut Store, id: &str, rev: u32, who: &str, req: Value) -> Result<Value> {
    let result = match req["method"].as_str() {
        Some("initialize") => {
            json!({"protocolVersion":"2025-06-18","capabilities":{"tools":{}},"serverInfo":{"name":"archsh","version":env!("CARGO_PKG_VERSION")}})
        }
        Some("tools/list") => {
            let mut list = vec![];
            for name in [
                "directory",
                "inbox",
                "send",
                "reply",
                "acknowledge",
                "resolve",
                "escalate",
            ] {
                let schema = match name {
                    "send" | "reply" => crate::provider::schema::<Send>(),
                    "directory" | "inbox" => {
                        json!({"type":"object","properties":{},"additionalProperties":false})
                    }
                    _ => {
                        json!({"type":"object","properties":{"id":{"type":"integer"}},"required":["id"],"additionalProperties":false})
                    }
                };
                // Each tool says its own rule: a small model reads no more.
                let rule = match name {
                    "directory" => "List the IDs that you can write to.",
                    "inbox" => "Read the messages that wait for you.",
                    "send" => {
                        "Send one new message. Set reply_to to 0. To wait for the answer, write the answer that you need in required. Leave required empty when you do not wait. A sent message is sent: do not return it again in your reply."
                    }
                    "reply" => {
                        "Answer a message. Set reply_to to the ID of that message and leave required empty."
                    }
                    "acknowledge" => "Mark the message with this ID as read.",
                    "resolve" => {
                        "Close your own question with this ID after you checked its answer."
                    }
                    _ => {
                        "Pass the question with this ID on to the architect, or from the architect to the human."
                    }
                };
                let text = format!("{rule} This tool works within the approved revision only.");
                list.push(json!({"name":name,"inputSchema":schema,"description":text}));
            }
            json!({"tools":list})
        }
        Some("tools/call") => {
            let tool = req["params"]["name"].as_str().context("Missing tool")?;
            let args = req["params"].get("arguments").cloned().unwrap_or(json!({}));
            let v = db.change(id, rev, |r| call(r, who, tool, args))?;
            json!({"content":[{"type":"text","text":v.to_string()}]})
        }
        _ => bail!("Unsupported RPC"),
    };
    Ok(json!({"jsonrpc":"2.0","id":req["id"],"result":result}))
}
fn line(r: &mut impl BufRead) -> Result<Vec<u8>> {
    let mut buf = vec![];
    r.take(65537).read_until(b'\n', &mut buf)?;
    ensure!(buf.len() <= 65536, "RPC frame too large");
    Ok(buf)
}
impl Endpoint {
    pub fn bind(root: &Path, r: &Run, who: &str) -> Result<Self> {
        ensure!(
            r.active()
                && r.tasks
                    .get(who)
                    .is_some_and(|t| t.status == Status::Running),
            "No reserved turn"
        );
        let temp = tempfile::Builder::new()
            .prefix("archsh-")
            .tempdir_in("/tmp")?;
        private(temp.path())?;
        let path = temp.path().join("bus");
        let listener = UnixListener::bind(&path)?;
        let (stop, rx) = std::sync::mpsc::channel();
        let mut db = Store::open(root)?;
        let (id, rev, who) = (r.id.clone(), r.revision, who.to_owned());
        let handle = thread::spawn(move || {
            for socket in listener.incoming().take(512) {
                if rx.try_recv().is_ok() {
                    break;
                }
                let Ok(mut socket) = socket else { break };
                let limit = Some(Duration::from_secs(2));
                let _ = socket.set_read_timeout(limit);
                let _ = socket.set_write_timeout(limit);
                let req = line(&mut BufReader::new(&socket))
                    .ok()
                    .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                    .unwrap_or_default();
                let result=dispatch(&mut db,&id,rev,&who,req.clone()).unwrap_or_else(|e|json!({"jsonrpc":"2.0","id":req["id"],"error":{"code":-32602,"message":clean(&e.to_string())}}));
                let _ = writeln!(socket, "{result}");
            }
        });
        Ok(Self {
            _temp: temp,
            path,
            stop,
            handle: Some(handle),
        })
    }
}
fn relay(path: &Path, req: &Value) -> Result<String> {
    let mut stream = UnixStream::connect(path)?;
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    writeln!(stream, "{req}")?;
    let mut response = String::new();
    stream.take(1024 * 1024).read_to_string(&mut response)?;
    Ok(response.trim_end().into())
}
/// One failed request must not end the tool server for the rest of a turn.
/// Answer it with a JSON-RPC error and keep reading.
pub fn bridge(path: &Path) -> Result<()> {
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    loop {
        let mut buf = vec![];
        if input.by_ref().take(65537).read_until(b'\n', &mut buf)? == 0 {
            return Ok(());
        }
        let mut req = serde_json::from_slice::<Value>(&buf).ok();
        if buf.len() > 65536 {
            // Drop the rest of an oversized frame and stay in step.
            if !buf.ends_with(b"\n") {
                input.skip_until(b'\n')?;
            }
            req = None;
        }
        let failed = |id: &Value, why: String| {
            json!({"jsonrpc":"2.0","id":id,"error":{"code":-32600,"message":clean(&why)}})
                .to_string()
        };
        let reply = match &req {
            _ if buf.trim_ascii().is_empty() => continue,
            None => failed(&Value::Null, "Invalid or oversized request".into()),
            Some(req) if req.get("id").is_none() => continue,
            Some(req) => relay(path, req).unwrap_or_else(|e| failed(&req["id"], format!("{e:#}"))),
        };
        writeln!(output, "{reply}")?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::{sample, send};
    #[test]
    fn tools_and_privileges() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut db = Store::open(dir.path())?;
        let mut r = sample()?;
        db.insert(&r)?;
        for method in ["initialize", "tools/list"] {
            let reply = dispatch(&mut db, "demo", 1, "write", json!({"id":4,"method":method}))?;
            assert_eq!(reply["id"], 4);
            // Each of the seven tools states its own rule.
            if let Some(tools) = reply["result"]["tools"].as_array() {
                let said = |name: &str, rule: &str| {
                    let tool = tools.iter().find(|tool| tool["name"] == name).unwrap();
                    tool["description"].as_str().unwrap().contains(rule)
                };
                assert_eq!(tools.len(), 7);
                assert!(said("send", "write the answer that you need in required"));
                assert!(said("send", "do not return it again in your reply"));
                assert!(said("reply", "Set reply_to to the ID of that message"));
                assert!(said("escalate", "on to the architect"));
            }
        }
        assert!(dispatch(&mut db, "demo", 1, "write", json!({})).is_err());
        assert!(call(&mut r, "write", "directory", json!({})).is_err());
        r.approve(&r.digest())?;
        r.tasks.get_mut("write").unwrap().status = Status::Running;
        assert!(call(&mut r, "write", "directory", json!({}))?.is_array());
        // A pause stops dispatch, not the tools of a turn that is running.
        r.phase = Phase::Paused;
        assert!(call(&mut r, "write", "inbox", json!({}))?.is_array());
        r.phase = Phase::Running;
        assert!(call(&mut r, "write", "unknown", json!({})).is_err());
        assert!(call(&mut r, "write", "send", json!({"feature":"other"})).is_err());
        let invalid = send(HUMAN, "new", Kind::Finding, "Not a reply", "", 0);
        assert!(call(&mut r, "write", "reply", json!(invalid)).is_err());
        r.send(
            "write",
            send(HUMAN, "ask", Kind::Question, "Base?", "branch", 0),
        )?;
        assert!(call(&mut r, "write", "escalate", json!({"id":2})).is_err());
        call(&mut r, "write", "escalate", json!({"id":1}))?;
        r.human("write", "main".into(), 1)?;
        r.tasks.get_mut("write").unwrap().status = Status::Running;
        call(&mut r, "write", "escalate", json!({"id":2}))?;
        call(&mut r, "write", "acknowledge", json!({"id":2}))?;
        call(&mut r, "write", "resolve", json!({"id":1}))?;
        assert!(r.messages[0].resolved);
        assert!(line(&mut &vec![b'a'; 65537][..]).is_err());
        Ok(())
    }
}
