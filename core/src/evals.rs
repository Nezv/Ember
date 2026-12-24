//! Evaluations: what a better model checks of what other models did, when the person says so. Run on a
//! card puts its workers here as one waiting batch; the person splits, appends, removes, and sends
//! a batch or all of them. A batch is what one Evaluator sees together, in a context of its own:
//! one line, then each worker's instructions (its prompt, word for word) and its report. Nothing
//! else is said to it, so nothing else colours what it finds.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::threads::{Core, NewChat, Role, Status, ThreadInfo, now_ms};

pub const HEADER: &str = "Evaluate this agent's work against the provided task instructions";
/// An Evaluator that stops writing is given this long to go on by itself.
const QUIET_MS: u64 = 8_000;

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Batch {
    pub id: u32,
    pub project: String,
    /// The threads whose work it holds, in order.
    pub threads: Vec<u32>,
    /// waiting, sent or done.
    pub status: String,
    /// The Evaluator's chat, once sent.
    pub evaluator: Option<u32>,
    /// What it found: its last words.
    pub result: Option<String>,
    pub at: u64,
}

/// The thread's work is over, for now: there is something to judge.
pub fn ended(t: &ThreadInfo) -> bool {
    !t.busy && t.background == 0 && t.prompt_at > 0 && !matches!(t.status, Status::Starting | Status::Running | Status::Attention | Status::Limited)
}

impl Core {
    fn tell_evals(&self) {
        self.emit("evals", json!(self.evals.all()));
    }

    fn change_evals<R>(&self, f: impl FnOnce(&mut Vec<Batch>) -> R) -> R {
        let r = self.evals.change(|l| {
            let r = f(l);
            l.retain(|b| !b.threads.is_empty());
            // The last hundred that are over; what waits is never dropped.
            let over = l.iter().filter(|b| b.status == "done").count().saturating_sub(100);
            let mut left = over;
            l.retain(|b| b.status != "done" || left == 0 || {
                left -= 1;
                false
            });
            r
        });
        self.tell_evals();
        r
    }

    /// Puts threads up for evaluation, as one batch; `with`: threads whose waiting batch they join.
    /// A thread waits only once.
    pub fn await_evaluation(&self, project: &str, threads: &[u32], with: &[u32]) {
        self.change_evals(|l| {
            let new: Vec<u32> = threads.iter().copied().filter(|t| !l.iter().any(|b| b.status == "waiting" && b.threads.contains(t))).collect();
            if new.is_empty() {
                return;
            }
            if let Some(b) = l.iter_mut().find(|b| b.status == "waiting" && b.threads.iter().any(|t| with.contains(t))) {
                b.threads.extend(new);
                return;
            }
            let id = next(l);
            l.push(Batch { id, project: project.into(), threads: new, status: "waiting".into(), at: now_ms(), ..Default::default() });
        });
    }

    /// Takes a thread out of its waiting batch into one of its own, right after it.
    pub fn split_eval(&self, id: u32, thread: u32) -> anyhow::Result<()> {
        self.change_evals(|l| {
            let at = waiting(l, id)?;
            if l[at].threads.len() < 2 || !l[at].threads.contains(&thread) {
                anyhow::bail!("there is nothing to split");
            }
            l[at].threads.retain(|t| *t != thread);
            let own = Batch { id: next(l), threads: vec![thread], result: None, evaluator: None, ..l[at].clone() };
            l.insert(at + 1, own);
            Ok(())
        })
    }

    /// Appends a waiting batch to another of the same project.
    pub fn append_eval(&self, id: u32, to: u32) -> anyhow::Result<()> {
        self.change_evals(|l| {
            let (from, into) = (waiting(l, id)?, waiting(l, to)?);
            if from == into || l[from].project != l[into].project {
                anyhow::bail!("these two can't be put together");
            }
            let moved = std::mem::take(&mut l[from].threads);
            l[into].threads.extend(moved);
            Ok(())
        })
    }

    /// Takes a thread, or the whole batch, off the waiting list.
    pub fn drop_eval(&self, id: u32, thread: Option<u32>) -> anyhow::Result<()> {
        self.change_evals(|l| {
            let at = waiting(l, id)?;
            match thread {
                Some(t) => l[at].threads.retain(|x| *x != t),
                None => l[at].threads.clear(),
            }
            Ok(())
        })
    }

    /// Takes threads that are no longer there off the waiting list.
    pub fn forget_evals(&self, threads: &[u32]) {
        if self.evals.list.lock().unwrap().iter().any(|b| b.status == "waiting" && b.threads.iter().any(|t| threads.contains(t))) {
            self.change_evals(|l| l.iter_mut().filter(|b| b.status == "waiting").for_each(|b| b.threads.retain(|t| !threads.contains(t))));
        }
    }

    /// The very text a batch's Evaluator gets: of the threads that have ended.
    pub fn eval_text(&self, threads: &[u32]) -> String {
        let done: Vec<ThreadInfo> = threads.iter().filter_map(|id| self.get(*id)).filter(ended).collect();
        let many = done.len() > 1;
        let mut out = HEADER.to_string();
        for (n, t) in done.iter().enumerate() {
            let which = if many { format!(" {}", n + 1) } else { String::new() };
            out.push_str(&format!("\n\n# Instructions{which}\n\n{}\n\n# Report{which}\n\n{}", self.instructions(t), self.report_of(t)));
        }
        out
    }

    /// The prompt a thread works on: its task, or the first thing the person wrote.
    fn instructions(&self, t: &ThreadInfo) -> String {
        t.task.clone().filter(|p| !p.trim().is_empty()).or_else(|| self.first_words(t.id)).unwrap_or_else(|| "(none)".into()).trim().to_string()
    }

    fn report_of(&self, t: &ThreadInfo) -> String {
        match t.report.as_ref().filter(|r| r.at >= t.prompt_at) {
            Some(r) => [Some(r.summary.trim().to_string()), r.details.as_ref().map(|d| d.trim().to_string())].into_iter().flatten().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n\n"),
            None => self.last_words(t.id).unwrap_or_else(|| "(it ended without a report)".into()).trim().to_string(),
        }
    }

    /// Sends a waiting batch to an Evaluator of its own: the threads that have ended go, the others
    /// wait on. Tells the Evaluator's thread.
    pub fn evaluate(&self, id: u32) -> anyhow::Result<u32> {
        let b = self.evals.all().into_iter().find(|b| b.id == id && b.status == "waiting").ok_or_else(|| anyhow::anyhow!("this batch is no longer waiting"))?;
        let (ready, rest): (Vec<u32>, Vec<u32>) = b.threads.iter().partition(|t| self.get(**t).as_ref().is_some_and(ended));
        if ready.is_empty() {
            anyhow::bail!("its work has not ended yet");
        }
        let numbers: Vec<String> = ready.iter().filter_map(|t| self.get(*t)).map(|t| format!("#{}", t.number)).collect();
        let evaluator = self.open_fresh(&NewChat { role: Some(Role::Evaluator), cwd: b.project.clone(), text: self.eval_text(&ready), ..Default::default() }, Some(format!("Evaluate {}", numbers.join(", "))))?;
        self.change_evals(|l| {
            let Some(at) = l.iter().position(|x| x.id == id) else { return };
            if !rest.is_empty() {
                let own = Batch { id: next(l), threads: rest, ..l[at].clone() };
                l.push(own);
            }
            let x = &mut l[at];
            x.threads = ready;
            x.status = "sent".into();
            x.evaluator = Some(evaluator);
            x.at = now_ms();
        });
        Ok(evaluator)
    }

    /// Every waiting batch of a project that has something ended in it.
    pub fn evaluate_all(&self, project: &str) -> anyhow::Result<usize> {
        let key = crate::inherit::norm(project);
        let ready: Vec<u32> = self
            .evals
            .all()
            .into_iter()
            .filter(|b| b.status == "waiting" && crate::inherit::norm(&b.project) == key)
            .filter(|b| b.threads.iter().any(|t| self.get(*t).as_ref().is_some_and(ended)))
            .map(|b| b.id)
            .collect();
        if ready.is_empty() {
            anyhow::bail!("nothing that waits has ended yet");
        }
        for id in &ready {
            self.evaluate(*id)?;
        }
        Ok(ready.len())
    }

    /// Evaluations that are over: what was found goes to the chat that proposed the work.
    pub(crate) fn evals_over(&self, now: u64) {
        for b in self.evals.all().into_iter().filter(|b| b.status == "sent") {
            let e = b.evaluator.and_then(|id| self.get(id));
            let over = e.as_ref().is_none_or(|e| ended(e) && now.saturating_sub(e.status_at.max(e.activity_at)) > QUIET_MS);
            if !over {
                continue;
            }
            let found = e.and_then(|e| self.last_words(e.id));
            self.change_evals(|l| {
                if let Some(x) = l.iter_mut().find(|x| x.id == b.id) {
                    x.status = "done".into();
                    x.result = found.clone();
                }
            });
            let Some(found) = found else { continue };
            let judged: Vec<ThreadInfo> = b.threads.iter().filter_map(|t| self.get(*t)).collect();
            let mut parents: Vec<u32> = judged.iter().filter_map(|t| t.parent).collect();
            parents.sort_unstable();
            parents.dedup();
            for p in parents {
                let names: Vec<String> = judged.iter().filter(|t| t.parent == Some(p)).map(|t| format!("Thread #{} \"{}\"", t.number, t.title)).collect();
                self.notify(p, &format!("{} was evaluated.\n\n{}", names.join(", "), crate::threads::truncate(&found, 8000)));
            }
        }
    }
}

fn next(l: &[Batch]) -> u32 {
    l.iter().map(|b| b.id).max().unwrap_or(0) + 1
}

fn waiting(l: &[Batch], id: u32) -> anyhow::Result<usize> {
    l.iter().position(|b| b.id == id && b.status == "waiting").ok_or_else(|| anyhow::anyhow!("this batch is no longer waiting"))
}

/// A batch as the window shows it is in `evals`; this is what it would send.
pub fn preview(core: &Core, a: &Value) -> Value {
    let threads: Vec<u32> = a["threads"].as_array().into_iter().flatten().filter_map(|t| t.as_u64().map(|t| t as u32)).collect();
    json!(core.eval_text(&threads))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::ProcEvent;
    use crate::threads::testing;

    /// An Orchestrator, and three workers run from one card.
    fn run(core: &Core, dir: &std::path::Path) -> (u32, Vec<u32>) {
        let o = core.open_seat(Role::Orchestrator, &dir.to_string_lossy()).unwrap();
        let w = |n: u32| json!({ "title": format!("W{n}"), "brief": format!("Do part {n}"), "account": "sub" });
        let c = core.propose(o, &json!({ "summary": "s", "workers": [w(1), w(2), w(3)] }), None).unwrap();
        assert!(core.evals.all().is_empty(), "nothing waits before Run");
        core.run_card(c.id).unwrap();
        (o, core.card(c.id).unwrap().workers.iter().filter_map(|w| w.thread).collect())
    }

    #[test]
    fn run_puts_its_workers_up_and_the_evaluator_sees_the_line_the_instructions_and_the_report_alone() {
        let (core, spawner, d) = testing::core();
        let (o, t) = run(&core, d.path());
        let b = core.evals.all();
        assert_eq!((b.len(), &b[0].threads, b[0].status.as_str()), (1, &t, "waiting"));
        assert!(core.evaluate(b[0].id).is_err(), "nothing has ended");
        core.report(t[0], "done", "Did part 1.", Some("Tests pass.".into())).unwrap();
        core.report(t[1], "blocked", "Which lamp?", None).unwrap();
        let e = core.evaluate(b[0].id).unwrap();
        let sent = spawner.of(e).sent.lock().unwrap().clone();
        assert_eq!(sent, ["Evaluate this agent's work against the provided task instructions\n\n# Instructions 1\n\nDo part 1\n\n# Report 1\n\nDid part 1.\n\nTests pass.\n\n# Instructions 2\n\nDo part 2\n\n# Report 2\n\nWhich lamp?"]);
        let (spec, _) = spawner.last();
        assert!(!spec.args.contains(&"--append-system-prompt-file".to_string()), "Workstation says nothing else to it");
        let l = core.evals.all();
        assert_eq!((l.len(), l[0].status.as_str(), &l[1].threads, l[1].status.as_str()), (2, "sent", &vec![t[2]], "waiting"), "the one still at work waits on");
        // Another batch, another Evaluator: neither sees the other's.
        core.report(t[2], "done", "Did part 3.", None).unwrap();
        assert_eq!(core.evaluate_all(&d.path().to_string_lossy()).unwrap(), 1);
        let l = core.evals.all();
        assert_ne!(l[0].evaluator, l[1].evaluator);
        assert_eq!(spawner.of(l[1].evaluator.unwrap()).sent.lock().unwrap()[0], format!("{HEADER}\n\n# Instructions\n\nDo part 3\n\n# Report\n\nDid part 3."));
        // It is over: what it found goes to the Orchestrator.
        spawner.of(e).emit(ProcEvent::TurnEnded { error: false });
        *spawner.of(e).said.lock().unwrap() = Some("Part 1 has no error handling.".into());
        core.evals_over(now_ms() + 60_000);
        let l = core.evals.all();
        assert_eq!((l[0].status.as_str(), l[0].result.as_deref()), ("done", Some("Part 1 has no error handling.")));
        assert!(spawner.of(o).sent.lock().unwrap().iter().any(|m| m.contains("was evaluated") && m.contains("no error handling")));
    }

    #[test]
    fn waiting_batches_are_split_appended_and_dropped() {
        let (core, _s, d) = testing::core();
        let (_, t) = run(&core, d.path());
        let shape = || core.evals.all().iter().map(|b| b.threads.clone()).collect::<Vec<_>>();
        let id = core.evals.all()[0].id;
        core.split_eval(id, t[1]).unwrap();
        assert_eq!(shape(), [vec![t[0], t[2]], vec![t[1]]]);
        assert!(core.split_eval(core.evals.all()[1].id, t[1]).is_err(), "alone already");
        let own = core.evals.all()[1].id;
        core.append_eval(own, id).unwrap();
        assert_eq!(shape(), [vec![t[0], t[2], t[1]]]);
        assert!(core.append_eval(id, id).is_err());
        core.drop_eval(id, Some(t[2])).unwrap();
        assert_eq!(shape(), [vec![t[0], t[1]]]);
        core.await_evaluation(&d.path().to_string_lossy(), &[t[0], t[2]], &[]);
        assert_eq!(shape(), [vec![t[0], t[1]], vec![t[2]]], "a thread waits only once");
        core.drop_eval(id, None).unwrap();
        assert_eq!(shape(), [vec![t[2]]]);
    }
}
