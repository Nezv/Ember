//! A thread's process: claude.exe in a ConPTY (portable-pty). Output goes to a 1 MB ring buffer
//! (replayed to a terminal view that attaches late), to a headless vt100 screen (what
//! `read_thread_output` reads), and to the attached view. The registry only sees the `Proc` trait,
//! so tests use a fake.

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::accounts::EnvPlan;

pub const RING_BYTES: usize = 1 << 20;
const SCROLLBACK: usize = 5000;

/// What a thread is launched with.
#[derive(Clone, Debug, Default)]
pub struct LaunchSpec {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: PathBuf,
    pub env: EnvPlan,
    pub cols: u16,
    pub rows: u16,
}

/// Things the process notices on its own.
#[derive(Clone, Debug, PartialEq)]
pub enum ProcEvent {
    /// The process ended.
    Exited(Option<u32>),
    /// Claude Code printed its usage-limit message.
    Limited,
    /// Something on screen waits for a person (the folder trust question).
    NeedsYou,
}

pub type OutputSink = Box<dyn Fn(Vec<u8>) + Send + Sync>;
pub type EventSink = Box<dyn Fn(ProcEvent) + Send + Sync>;

pub trait Proc: Send + Sync {
    fn write(&self, data: &[u8]) -> anyhow::Result<()>;
    fn resize(&self, cols: u16, rows: u16) -> anyhow::Result<()>;
    fn kill(&self);
    /// The last `lines` lines of the screen and its scrollback, as plain text.
    fn screen_text(&self, lines: usize) -> String;
    /// Replays the buffered output into `sink`, then streams new output to it (replacing any
    /// earlier sink).
    fn attach(&self, sink: OutputSink);
}

pub trait Spawner: Send + Sync {
    fn spawn(&self, spec: &LaunchSpec, events: EventSink) -> anyhow::Result<Arc<dyn Proc>>;
}

/// Output kept for one process.
pub struct TermState {
    ring: VecDeque<u8>,
    parser: vt100::Parser,
    sink: Option<OutputSink>,
    /// The end of the previous chunk's text, so a message split across two reads is still seen.
    tail: String,
    /// What the rendered screen showed at the last chunk: a message is reported when it appears.
    on_screen: Vec<ProcEvent>,
}

impl TermState {
    pub fn new(rows: u16, cols: u16) -> Self {
        TermState { ring: VecDeque::new(), parser: vt100::Parser::new(rows, cols, SCROLLBACK), sink: None, tail: String::new(), on_screen: vec![] }
    }

    /// Takes a chunk of output; returns what it noticed in it.
    pub fn feed(&mut self, chunk: &[u8]) -> Vec<ProcEvent> {
        self.ring.extend(chunk);
        let over = self.ring.len().saturating_sub(RING_BYTES);
        if over > 0 {
            self.ring.drain(..over);
        }
        let parser = &mut self.parser;
        let ok = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| parser.process(chunk))).is_ok();
        if !ok {
            let (rows, cols) = self.parser.screen().size();
            self.parser = vt100::Parser::new(rows, cols, SCROLLBACK);
        }
        if let Some(sink) = &self.sink {
            sink(chunk.to_vec());
        }
        let plain = String::from_utf8_lossy(&strip_ansi_escapes::strip(chunk)).to_lowercase();
        let text = format!("{}{}", self.tail, plain);
        let keep = text.char_indices().rev().nth(80).map(|(i, _)| i).unwrap_or(0);
        self.tail = text[keep..].to_string();
        let mut found = detect(&text);
        // The TUI draws with cursor moves, so the stream alone misses words: read the screen too.
        let now = detect(&self.parser.screen().contents().to_lowercase());
        for e in &now {
            if !self.on_screen.contains(e) && !found.contains(e) {
                found.push(e.clone());
            }
        }
        self.on_screen = now;
        found
    }

    pub fn attach(&mut self, sink: OutputSink) {
        let (a, b) = self.ring.as_slices();
        let mut all = Vec::with_capacity(a.len() + b.len());
        all.extend_from_slice(a);
        all.extend_from_slice(b);
        if !all.is_empty() {
            sink(all);
        }
        self.sink = Some(sink);
    }

    pub fn resize(&mut self, rows: u16, cols: u16) {
        self.parser.set_size(rows, cols);
    }

    pub fn screen_text(&mut self, want: usize) -> String {
        tail_text(&mut self.parser, want)
    }
}

/// Phrases Claude Code prints. Kept narrow: a thread *talking about* limits must not trip them.
fn detect(text: &str) -> Vec<ProcEvent> {
    let mut out = vec![];
    const LIMIT: [&str; 4] = ["hit your limit", "usage limit reached", "limit reached · resets", "limit reached ∙ resets"];
    if LIMIT.iter().any(|p| text.contains(p)) {
        out.push(ProcEvent::Limited);
    }
    if text.contains("do you trust the files in this folder") || text.contains("yes, i trust this folder") {
        out.push(ProcEvent::NeedsYou);
    }
    out
}

/// The last `want` lines of a vt100 screen including its scrollback.
///
/// vt100 0.15 can't scroll back further than the screen is tall (it underflows), so the screen
/// is made taller for the read: growing adds blank rows at the bottom and shrinking cuts them
/// off again, so nothing on it changes.
pub fn tail_text(parser: &mut vt100::Parser, want: usize) -> String {
    let (rows, cols) = parser.screen().size();
    let off = want.min(u16::MAX as usize - rows as usize);
    let tall = rows + off as u16;
    if off > 0 {
        parser.set_size(tall, cols);
    }
    parser.set_scrollback(off);
    let mut lines: Vec<String> = parser.screen().rows(0, cols).collect();
    parser.set_scrollback(0);
    if off > 0 {
        parser.set_size(rows, cols);
    }
    while lines.last().is_some_and(|l| l.trim().is_empty()) {
        lines.pop();
    }
    let start = lines.len().saturating_sub(want);
    lines[start..].iter().map(|l| l.trim_end()).collect::<Vec<_>>().join("\n")
}

// ---------------------------------------------------------------------------------------------
// The real thing.

pub struct PtySpawner;

struct PtyProc {
    term: Arc<Mutex<TermState>>,
    writer: Mutex<Box<dyn Write + Send>>,
    master: Arc<Mutex<Option<Box<dyn portable_pty::MasterPty + Send>>>>,
    killer: Mutex<Box<dyn portable_pty::ChildKiller + Send + Sync>>,
}

impl Spawner for PtySpawner {
    fn spawn(&self, spec: &LaunchSpec, events: EventSink) -> anyhow::Result<Arc<dyn Proc>> {
        use portable_pty::{CommandBuilder, PtySize, native_pty_system};
        let size = PtySize { rows: spec.rows.max(5), cols: spec.cols.max(20), pixel_width: 0, pixel_height: 0 };
        let pair = native_pty_system().openpty(size)?;
        let mut cmd = CommandBuilder::new(&spec.program);
        cmd.args(&spec.args);
        cmd.cwd(&spec.cwd);
        for k in &spec.env.remove {
            cmd.env_remove(k);
        }
        for (k, v) in &spec.env.set {
            cmd.env(k, v);
        }
        let mut child = pair.slave.spawn_command(cmd)?;
        drop(pair.slave);
        let mut reader = pair.master.try_clone_reader()?;
        let writer = pair.master.take_writer()?;
        let killer = child.clone_killer();
        let term = Arc::new(Mutex::new(TermState::new(size.rows, size.cols)));
        let master = Arc::new(Mutex::new(Some(pair.master)));
        let events: Arc<EventSink> = Arc::new(events);

        let t = term.clone();
        let ev = events.clone();
        std::thread::Builder::new().name("pty-read".into()).spawn(move || {
            let mut buf = vec![0u8; 64 * 1024];
            loop {
                let n = match reader.read(&mut buf) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => n,
                };
                let found = t.lock().unwrap().feed(&buf[..n]);
                // The registry decides what each means (and ignores repeats).
                for e in found {
                    ev(e);
                }
            }
        })?;

        let m = master.clone();
        std::thread::Builder::new().name("pty-wait".into()).spawn(move || {
            let code = child.wait().ok().map(|s| s.exit_code());
            // Closing the master ends the reader on ConPTY.
            m.lock().unwrap().take();
            events(ProcEvent::Exited(code));
        })?;

        Ok(Arc::new(PtyProc { term, writer: Mutex::new(writer), master, killer: Mutex::new(killer) }))
    }
}

impl Proc for PtyProc {
    fn write(&self, data: &[u8]) -> anyhow::Result<()> {
        let mut w = self.writer.lock().unwrap();
        w.write_all(data)?;
        w.flush()?;
        Ok(())
    }

    fn resize(&self, cols: u16, rows: u16) -> anyhow::Result<()> {
        let (cols, rows) = (cols.max(20), rows.max(5));
        if let Some(m) = self.master.lock().unwrap().as_ref() {
            m.resize(portable_pty::PtySize { rows, cols, pixel_width: 0, pixel_height: 0 })?;
        }
        self.term.lock().unwrap().resize(rows, cols);
        Ok(())
    }

    fn kill(&self) {
        let _ = self.killer.lock().unwrap().kill();
    }

    fn screen_text(&self, lines: usize) -> String {
        self.term.lock().unwrap().screen_text(lines)
    }

    fn attach(&self, sink: OutputSink) {
        self.term.lock().unwrap().attach(sink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_keeps_the_last_megabyte_and_replays_it() {
        let mut t = TermState::new(24, 80);
        t.feed(&vec![b'a'; RING_BYTES]);
        t.feed(b"end");
        let got = Arc::new(Mutex::new(Vec::new()));
        let g = got.clone();
        t.attach(Box::new(move |b| g.lock().unwrap().extend(b)));
        t.feed(b"!");
        let got = got.lock().unwrap();
        assert_eq!(got.len(), RING_BYTES + 1);
        assert!(got.ends_with(b"end!"));
    }

    #[test]
    fn screen_text_reads_scrollback() {
        let mut t = TermState::new(5, 40);
        for i in 0..30 {
            t.feed(format!("line {i}\r\n").as_bytes());
        }
        let text = t.screen_text(12);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 12);
        assert_eq!(lines[0], "line 18");
        assert_eq!(lines[11], "line 29");
        // Fewer lines than the screen.
        assert_eq!(t.screen_text(2), "line 28\nline 29");
    }

    #[test]
    fn colours_and_cursor_moves_do_not_reach_the_text() {
        let mut t = TermState::new(5, 40);
        t.feed(b"\x1b[31mred\x1b[0m \x1b[2Cgap");
        assert_eq!(t.screen_text(5), "red   gap");
    }

    #[test]
    fn limit_message_is_seen_even_split_across_reads() {
        let mut t = TermState::new(5, 80);
        assert!(t.feed(b"\x1b[1mYou've hit your").is_empty());
        assert_eq!(t.feed(b" limit \xc2\xb7 resets 5pm"), vec![ProcEvent::Limited]);
        let mut t = TermState::new(5, 80);
        assert!(t.feed(b"we should handle the usage limit later").is_empty());
        assert_eq!(t.feed(b"Do you trust the files in this folder?"), vec![ProcEvent::NeedsYou]);
    }

    #[test]
    fn trust_question_drawn_with_cursor_moves_is_seen_once() {
        // The TUI positions words with cursor moves, so the raw stream has no spaces in it.
        let mut t = TermState::new(10, 80);
        assert!(t.feed(b"\x1b[3;1H\x1b[2CNo,\x1b[1Cexit").is_empty());
        assert_eq!(t.feed(b"\x1b[4;3HYes,\x1b[1CI\x1b[1Ctrust\x1b[1Cthis\x1b[1Cfolder"), vec![ProcEvent::NeedsYou]);
        // Still on screen: not again.
        assert!(t.feed(b"\x1b[6;1Hx").is_empty());
        // Gone, then back: again.
        t.feed(b"\x1b[2J");
        assert_eq!(t.feed(b"\x1b[4;3HYes,\x1b[1CI\x1b[1Ctrust\x1b[1Cthis\x1b[1Cfolder"), vec![ProcEvent::NeedsYou]);
    }
}
