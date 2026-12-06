//! Talks to the bench through the `lab` CLI: `lab -j ...` for the bench, `lab run NAME -j ...`
//! for a component's tool. A serial port can be open in one process only, so each component has
//! one worker thread that runs its commands one at a time and pauses its live stream for them.

use serde_json::Value;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::Duration;

/// Runs `lab -j ARGS` and returns the last JSON line it printed, or the error it reported.
pub fn lab_json(args: &[String]) -> Result<Value, String> {
    let out = Command::new("lab")
        .arg("-j")
        .args(args)
        .output()
        .map_err(|e| format!("cannot run lab: {e}"))?;
    parse_reply(&out.stdout, &out.stderr)
}

fn parse_reply(stdout: &[u8], stderr: &[u8]) -> Result<Value, String> {
    let text = String::from_utf8_lossy(stdout);
    let last = text.lines().rev().find(|l| !l.trim().is_empty());
    match last.map(serde_json::from_str::<Value>) {
        Some(Ok(v)) => match v.get("error").and_then(Value::as_str) {
            Some(e) => Err(e.to_string()),
            None => Ok(v),
        },
        _ => {
            let err = String::from_utf8_lossy(stderr).trim().to_string();
            Err(if err.is_empty() { "no reply".into() } else { err })
        }
    }
}

fn tool_command(component: &str, args: &[String]) -> Command {
    let mut c = Command::new("lab");
    c.args(["run", component, "-j"]).args(args);
    c
}

pub enum Msg {
    /// Run a tool command; its reply comes back as Event::Done with the same tag.
    Run { tag: &'static str, args: Vec<String> },
    /// Keep a streaming command (a tool's log) running between other commands, or stop it.
    Live(Option<Vec<String>>),
}

pub enum Event {
    Line(Value),
    Done { tag: &'static str, result: Result<Value, String> },
    LiveError(String),
}

/// The worker of one component. Dropping it stops its thread and its live stream.
pub struct Worker {
    tx: flume::Sender<Msg>,
}

impl Worker {
    pub fn new(component: String) -> (Worker, flume::Receiver<Event>) {
        let (tx, rx) = flume::unbounded::<Msg>();
        let (etx, erx) = flume::unbounded::<Event>();
        thread::spawn(move || run_worker(component, rx, etx));
        (Worker { tx }, erx)
    }

    pub fn run(&self, tag: &'static str, args: &[&str]) {
        self.tx.send(Msg::Run { tag, args: args.iter().map(|s| s.to_string()).collect() }).ok();
    }

    pub fn run_owned(&self, tag: &'static str, args: Vec<String>) {
        self.tx.send(Msg::Run { tag, args }).ok();
    }

    pub fn live(&self, args: Option<&[&str]>) {
        self.tx.send(Msg::Live(args.map(|a| a.iter().map(|s| s.to_string()).collect()))).ok();
    }
}

struct Stream {
    child: Child,
}

impl Stream {
    fn start(component: &str, args: &[String], events: flume::Sender<Event>) -> Result<Stream, String> {
        let mut child = tool_command(component, args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot run lab: {e}"))?;
        let out = child.stdout.take().expect("piped stdout");
        let err = child.stderr.take().expect("piped stderr");
        thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                match serde_json::from_str::<Value>(&line) {
                    Ok(v) if v.get("error").is_some() => {
                        events.send(Event::LiveError(v["error"].as_str().unwrap_or("").into())).ok();
                    }
                    Ok(v) if v.get("summary").is_none() => {
                        if events.send(Event::Line(v)).is_err() {
                            return;
                        }
                    }
                    _ => {}
                }
            }
            let text: String = BufReader::new(err).lines().map_while(Result::ok).collect::<Vec<_>>().join(" ");
            if !text.is_empty() && !text.contains("KeyboardInterrupt") {
                events.send(Event::LiveError(text)).ok();
            }
        });
        Ok(Stream { child })
    }

    /// SIGTERM, so the tool closes the port and leaves the device as it found it.
    fn stop(mut self) {
        unsafe { libc::kill(self.child.id() as i32, libc::SIGTERM) };
        for _ in 0..50 {
            if matches!(self.child.try_wait(), Ok(Some(_))) {
                return;
            }
            thread::sleep(Duration::from_millis(50));
        }
        self.child.kill().ok();
        self.child.wait().ok();
    }

    fn running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

fn run_worker(component: String, rx: flume::Receiver<Msg>, events: flume::Sender<Event>) {
    let mut live: Option<Vec<String>> = None;
    let mut stream: Option<Stream> = None;
    let mut failures = 0u32;
    loop {
        let msg = match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(m) => Some(m),
            Err(flume::RecvTimeoutError::Timeout) => None,
            Err(flume::RecvTimeoutError::Disconnected) => break,
        };
        match msg {
            Some(Msg::Live(args)) => {
                if let Some(s) = stream.take() {
                    s.stop();
                }
                live = args;
                failures = 0;
            }
            Some(Msg::Run { tag, args }) => {
                if let Some(s) = stream.take() {
                    s.stop();
                }
                let result = tool_command(&component, &args)
                    .output()
                    .map_err(|e| format!("cannot run lab: {e}"))
                    .and_then(|o| parse_reply(&o.stdout, &o.stderr));
                if events.send(Event::Done { tag, result }).is_err() {
                    break;
                }
            }
            None => {}
        }
        // restart the stream when it ended (device replugged, error); back off after failures
        if let Some(args) = &live {
            if stream.as_mut().is_some_and(|s| !s.running()) {
                stream = None;
                failures += 1;
            }
            if stream.is_none() && failures < 5 {
                match Stream::start(&component, args, events.clone()) {
                    Ok(s) => stream = Some(s),
                    Err(e) => {
                        events.send(Event::LiveError(e)).ok();
                        failures += 1;
                    }
                }
            }
        }
    }
    if let Some(s) = stream.take() {
        s.stop();
    }
}
