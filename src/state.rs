use crate::model::*;
use anyhow::{Context, Result, ensure};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
#[derive(Copy, Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Phase {
    Review,
    Declined,
    Running,
    Paused,
    Blocked,
    Cancelled,
    Ready,
}
#[derive(Copy, Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Status {
    #[default]
    Pending,
    Running,
    Waiting,
    Passed,
    Failed,
    Unknown,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Attempt {
    pub status: Status,
    pub turns: u32,
    pub started: u64,
    pub source: String,
    pub result: String,
    pub session: String,
    pub actual: String,
    pub evidence: String,
    pub changed: Vec<String>,
    pub cursor: u64,
    pub tokens: u64,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Question,
    Answer,
    Finding,
    Decision,
    Escalation,
    Note,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Send {
    pub key: String,
    pub to: String,
    pub kind: Kind,
    pub body: String,
    pub required: String,
    pub reply_to: u64,
    pub artifacts: Vec<String>,
}
/// A request as data, to compare two of them.
fn json(r: &Send) -> Option<serde_json::Value> {
    serde_json::to_value(r).ok()
}
/// The wanted answer of a question that a waiting step sent with none.
pub const ANY_ANSWER: &str = "An answer to this question.";
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Message {
    pub id: u64,
    pub thread: u64,
    #[serde(default)]
    pub feature: String,
    #[serde(default)]
    pub revision: u32,
    #[serde(default)]
    pub sender_turn: u32,
    #[serde(default)]
    pub recipient_turn: Option<u32>,
    pub from: String,
    pub sent: u64,
    pub request: Send,
    pub delivered: bool,
    pub held: bool,
    pub resolved: bool,
    pub escalated: u8,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Run {
    pub id: String,
    pub revision: u32,
    pub plan: Plan,
    pub phase: Phase,
    pub approval: String,
    pub tasks: BTreeMap<String, Attempt>,
    pub messages: Vec<Message>,
    pub events: Vec<String>,
    pub turns: u32,
    pub integrated: String,
    pub summary: String,
    pub pending: Vec<String>,
    pub coordinated: bool,
    pub decision: String,
    pub demo_step: usize,
}
impl Run {
    pub fn new(id: String, revision: u32, plan: Plan) -> Result<Self> {
        plan.validate()?;
        ensure!(crate::model::id(&id), "Invalid feature ID");
        let tasks = plan
            .proposal
            .jobs
            .iter()
            .map(|j| (j.id.clone(), Attempt::default()))
            .chain([(LEAD.into(), Attempt::default())])
            .collect();
        Ok(Self {
            id,
            revision,
            plan,
            phase: Phase::Review,
            approval: String::new(),
            tasks,
            messages: vec![],
            events: vec![],
            turns: 0,
            integrated: String::new(),
            summary: String::new(),
            pending: vec![],
            coordinated: false,
            decision: String::new(),
            demo_step: 0,
        })
    }
    pub fn digest(&self) -> String {
        hash(serde_json::to_vec(&(&self.id, self.revision, &self.plan)).unwrap())
    }
    pub fn event(&mut self, text: &str) {
        self.events.push(format!(
            "{}  {}",
            now(),
            clean(text).chars().take(1000).collect::<String>()
        ));
        if self.events.len() > 300 {
            self.events.remove(0);
        }
    }
    pub fn approve(&mut self, exact: &str) -> Result<()> {
        self.plan.validate()?;
        ensure!(
            self.phase == Phase::Review
                && self.plan.proposal.questions.is_empty()
                && self.digest() == exact,
            "Approval needs the current revision and resolved questions"
        );
        self.approval = exact.into();
        self.phase = Phase::Running;
        self.event(&format!("Human approved r{} {exact}", self.revision));
        Ok(())
    }
    pub fn active(&self) -> bool {
        self.phase == Phase::Running && self.approval == self.digest()
    }
    /// A pause stops new dispatch. A turn that is already running may still
    /// report its messages.
    pub fn approved(&self) -> bool {
        matches!(self.phase, Phase::Running | Phase::Paused) && self.approval == self.digest()
    }
    pub fn ready(&self) -> Vec<String> {
        if !self.active() {
            return vec![];
        }
        self.plan
            .proposal
            .jobs
            .iter()
            .filter(|j| {
                self.tasks[&j.id].status == Status::Pending
                    && j.needs
                        .iter()
                        .all(|n| self.tasks[n].status == Status::Passed)
            })
            .map(|j| j.id.clone())
            .collect()
    }
    pub fn complete(&self) -> bool {
        self.plan
            .proposal
            .jobs
            .iter()
            .all(|j| self.tasks[&j.id].status == Status::Passed)
    }
    pub fn reserve(&mut self, key: &str, digest: &str, source: &str) -> Result<()> {
        ensure!(
            self.active() && digest == self.approval && self.turns < self.plan.max_turns,
            "Inactive, stale approval or turn limit"
        );
        if key != LEAD {
            ensure!(
                self.ready().iter().any(|s| s == key) && self.pending.iter().any(|s| s == key),
                "Unapproved dispatch or unmet prerequisite"
            );
            ensure!(
                self.tasks
                    .values()
                    .filter(|t| t.status == Status::Running)
                    .count()
                    < 2,
                "Worker limit"
            );
        }
        let t = self.tasks.get_mut(key).context("Unknown assignment")?;
        ensure!(
            t.status != Status::Running && (t.source.is_empty() || t.source == source),
            "Duplicate attempt or changed input"
        );
        t.status = Status::Running;
        t.source = source.into();
        t.started = now();
        t.turns += 1;
        self.turns += 1;
        self.event(&format!("{key} started on {source}"));
        Ok(())
    }
    pub fn block(&mut self, key: &str, why: &str) {
        if let Some(t) = self.tasks.get_mut(key) {
            t.status = Status::Failed;
            t.evidence = clean(why).chars().take(2048).collect();
        }
        if self.phase != Phase::Cancelled {
            self.phase = Phase::Blocked;
        }
        self.event(&format!("Blocked {key}: {why}"));
    }
    pub fn recover(&mut self) {
        let mut interrupted = false;
        for task in self.tasks.values_mut() {
            if task.status == Status::Running {
                task.status = Status::Unknown;
                interrupted = true;
            }
        }
        if interrupted {
            if self.phase != Phase::Cancelled {
                self.phase = Phase::Blocked;
            }
            self.event("Interrupted turn. Inspect the worktree and replan before retrying.");
        }
    }
    pub fn outstanding(&self) -> impl Iterator<Item = &Message> {
        self.messages
            .iter()
            .filter(|m| !m.resolved && !m.request.required.is_empty())
    }
    /// An answer counts while it is on its way to the requester, or while the
    /// requester's turn is still running and may be reading it. A requester
    /// that ends its turn with the thread open has an open question again.
    pub fn answered(&self, thread: u64) -> bool {
        let asker = &self.messages[(thread - 1) as usize].from;
        let reading = self
            .tasks
            .get(asker)
            .is_some_and(|t| t.status == Status::Running);
        self.messages.iter().any(|m| {
            m.thread == thread
                && m.request.kind == Kind::Answer
                && !m.held
                && m.request.to == *asker
                && (reading || !m.delivered)
        })
    }
    pub fn question(&self, mid: u64) -> Option<&Message> {
        self.outstanding()
            .find(|q| q.id == mid && !q.held && !self.answered(q.id))
    }
    pub fn needs_human(&self, m: &Message) -> bool {
        !m.held && (m.request.to == HUMAN || m.escalated == 2) && !self.answered(m.id)
    }
    pub fn needs_architect(&self) -> bool {
        self.outstanding()
            .any(|q| !q.held && q.escalated == 1 && !self.answered(q.id))
    }
    pub fn review_escalations(&mut self, reviewed: &[u64]) {
        for &mid in reviewed {
            if !self.answered(mid) {
                self.escalate(mid);
            }
        }
    }
    pub fn send(&mut self, from: &str, r: Send) -> Result<u64> {
        // A turn that was running when the user paused may still report.
        // The human answers a running feature, as before.
        let open = if from == HUMAN {
            self.active()
        } else {
            self.approved()
        };
        ensure!(
            open && self.plan.route(from, &r.to),
            "No approved route from {from} to {}",
            r.to
        );
        ensure!(
            id(&r.key)
                && !r.body.trim().is_empty()
                && r.body.len() + r.required.len() <= 4096
                && public(&r.body)
                && public(&r.required),
            "Unsafe or oversized message"
        );
        if let Some(old) = self
            .messages
            .iter()
            .find(|m| m.from == from && m.request.key == r.key)
        {
            ensure!(
                serde_json::to_value(&old.request)? == serde_json::to_value(&r)?,
                "Key already used"
            );
            return Ok(old.id);
        }
        // The budget limits automated traffic. It must not stop the human
        // from answering a question that work is waiting on.
        ensure!(
            self.messages.len() < self.plan.max_messages || (from == HUMAN && r.reply_to > 0),
            "Message budget reached"
        );
        // An artifact names a file that each assignment in the exchange can
        // already read. The architect and the human have no file scope.
        let reads = |who: &str, path: &String| {
            let scoped = |j: &Job| j.paths.contains(path) || j.references.contains(path);
            self.plan.job(who).map_or(true, scoped)
        };
        for path in &r.artifacts {
            ensure!(
                safe_path(path) && reads(from, path) && reads(&r.to, path),
                "Artifact is outside shared scope"
            );
        }
        let mid = self.messages.len() as u64 + 1;
        let mut thread = mid;
        if r.reply_to > 0 {
            let parent = self
                .messages
                .iter()
                .find(|m| m.id == r.reply_to)
                .context("Unknown reply target")?;
            thread = parent.thread;
            // The architect joins a thread only while it is escalated to it. A
            // question for the human, or one escalated further, waits for the human.
            let asked = &self.messages[(thread - 1) as usize];
            let lead = from == LEAD && asked.escalated == 1 && asked.request.to != HUMAN;
            ensure!(
                parent.from == r.to
                    && (parent.request.to == from || from == HUMAN || lead)
                    && !parent.held,
                "Not a participant"
            );
            ensure!(
                !self.messages[(thread - 1) as usize].resolved,
                "Closed thread"
            );
            if from != HUMAN
                && self
                    .messages
                    .iter()
                    .filter(|m| m.thread == thread && m.id != thread && m.from != HUMAN)
                    .count()
                    >= 6
            {
                self.escalate(thread);
                return Ok(thread);
            }
        } else {
            ensure!(r.kind != Kind::Answer, "Answer needs reply_to");
        }
        let mut unavailable = false;
        if !r.required.is_empty() {
            ensure!(
                r.kind == Kind::Question && r.reply_to == 0 && from != HUMAN,
                "Only a new question can block"
            );
            ensure!(
                !self.outstanding().any(|m| m.from == from),
                "Already waiting for an answer"
            );
            unavailable = self.stuck(from, &r.to);
            self.tasks.get_mut(from).context("No active sender")?.status = Status::Waiting;
        }
        self.event(&format!("Message #{mid} {from} → {} · {:?}", r.to, r.kind));
        self.messages.push(Message {
            id: mid,
            thread,
            feature: self.id.clone(),
            revision: self.revision,
            sender_turn: self.tasks.get(from).map_or(0, |t| t.turns),
            recipient_turn: None,
            from: from.into(),
            sent: now(),
            request: r,
            delivered: false,
            held: false,
            resolved: false,
            escalated: 0,
        });
        if unavailable {
            self.escalate(mid);
        }
        Ok(mid)
    }
    /// A question that its recipient cannot answer: the recipient waits for
    /// the asker, directly or through others, or it cannot run.
    fn stuck(&self, from: &str, to: &str) -> bool {
        let mut cursor = to.to_string();
        let mut visited = BTreeSet::new();
        while visited.insert(cursor.clone()) {
            if cursor == from {
                return true;
            }
            match self.outstanding().find(|m| m.from == cursor) {
                Some(m) => cursor = m.request.to.clone(),
                None => break,
            }
        }
        self.unavailable(from, to)
    }
    /// A message of a reply with the key of one that its sender sent before.
    /// The first one counts, because it may be on its way. If the reply says
    /// it in other words, the log says so. Says if the key was in use.
    fn repeats(&mut self, from: &str, r: &Send) -> bool {
        let same = |m: &&Message| m.from == from && m.request.key == r.key;
        let Some(old) = self.messages.iter().find(same) else {
            return false;
        };
        if json(&old.request) != json(r) {
            self.event(&format!("{from} repeated #{}", old.id));
        }
        true
    }
    /// A step waits for one answer at a time, and only a new question makes
    /// it wait. An earlier question of the sender closes if its answer came.
    /// If not, or if the message is no new question, it goes out with no
    /// wanted answer, and the log says so.
    fn sequence(&mut self, from: &str, r: &mut Send) {
        if r.required.is_empty() {
            return;
        }
        let open = self.outstanding().find(|m| m.from == from).map(|m| m.id);
        let new = r.kind == Kind::Question && r.reply_to == 0;
        if !new || open.is_some_and(|thread| self.resolve(from, thread).is_err()) {
            r.required.clear();
            self.event(&format!("{from} eased a message"));
        }
    }
    /// The messages of a reply. A reply uses quota, so a message with a
    /// defect must not lose it: the message is repaired where one repair
    /// exists, and left out where none does. The log says which.
    pub fn post(&mut self, from: &str, messages: Vec<Send>) {
        for mut r in messages {
            if self.repeats(from, &r) {
                continue;
            }
            self.sequence(from, &mut r);
            if let Err(why) = self.send(from, r) {
                self.event(&format!("{from} lost a message · {why}"));
            }
        }
    }
    /// A step that waits must wait for an answer. Its newest question of this
    /// turn that names no wanted answer becomes the one that it waits for,
    /// with the rules of each question that blocks. Says if there was one.
    pub fn require(&mut self, from: &str) -> bool {
        let turn = self.tasks.get(from).map_or(0, |t| t.turns);
        let plain = |m: &&Message| {
            let q = &m.request;
            let new = q.kind == Kind::Question && q.reply_to == 0 && q.required.is_empty();
            m.from == from && m.sender_turn == turn && new && !m.resolved
        };
        let Some(at) = self.messages.iter().rposition(|m| plain(&m)) else {
            return false;
        };
        let (mid, to) = (self.messages[at].id, self.messages[at].request.to.clone());
        let stuck = self.stuck(from, &to);
        self.messages[at].request.required = ANY_ANSWER.into();
        self.event(&format!("{from} repaired #{mid}"));
        if stuck {
            self.escalate(mid);
        }
        true
    }
    pub fn escalate(&mut self, thread: u64) {
        if let Some(m) = self
            .messages
            .iter_mut()
            .find(|m| m.id == thread && m.escalated < 2)
        {
            m.escalated = if m.from == LEAD || m.request.to == LEAD {
                2
            } else {
                m.escalated + 1
            };
            let to = if m.escalated == 1 { LEAD } else { HUMAN };
            self.event(&format!("Escalated #{thread} to {to}"));
        }
    }
    fn unavailable(&self, from: &str, recipient: &str) -> bool {
        if matches!(recipient, LEAD | HUMAN) {
            return false;
        }
        if matches!(
            self.tasks[recipient].status,
            Status::Passed | Status::Failed | Status::Unknown
        ) {
            return true;
        }
        // A downstream task cannot run to answer a prerequisite's question.
        self.plan.depends_on(recipient, from)
    }
    pub fn expired(&self, time: u64) -> Vec<u64> {
        self.outstanding()
            .filter(|m| {
                !m.held
                    && m.request.to != HUMAN
                    && m.escalated < 2
                    && !self.answered(m.id)
                    && ((m.escalated == 0 && self.unavailable(&m.from, &m.request.to))
                        || time.saturating_sub(m.sent) >= 900 * (u64::from(m.escalated) + 1))
            })
            .map(|q| q.id)
            .collect()
    }
    pub fn expire(&mut self, time: u64) {
        for thread in self.expired(time) {
            self.escalate(thread);
        }
    }
    pub fn inbox(&self, key: &str) -> Vec<Message> {
        self.messages
            .iter()
            .filter(|m| m.request.to == key && !m.held && !m.delivered && !m.resolved)
            .cloned()
            .collect()
    }
    pub fn ack(&mut self, key: &str, ids: &[u64]) {
        for m in &mut self.messages {
            if m.request.to == key && !m.delivered && !m.held && ids.contains(&m.id) {
                m.delivered = true;
                if let Some(t) = self.tasks.get_mut(key) {
                    m.recipient_turn = Some(t.turns);
                    t.cursor = t.cursor.max(m.id);
                } else {
                    m.recipient_turn = Some(0);
                }
            }
        }
    }
    pub fn resolve(&mut self, from: &str, thread: u64) -> Result<()> {
        ensure!(
            self.messages.iter().any(|m| m.thread == thread
                && m.request.kind == Kind::Answer
                && m.request.to == from
                && m.delivered),
            "No delivered answer"
        );
        let m = self
            .messages
            .iter_mut()
            .find(|m| {
                m.id == thread && m.from == from && m.request.kind == Kind::Question && !m.resolved
            })
            .context("Requester must resolve an open thread")?;
        m.resolved = true;
        self.event(&format!("{from} resolved #{thread}"));
        Ok(())
    }
    /// The threads that a reply closes. An entry that its sender cannot
    /// close does nothing, and the log says so: a wrong number in a reply
    /// must not lose the reply.
    pub fn settle(&mut self, from: &str, threads: &[u64]) {
        for &thread in threads {
            if self.resolve(from, thread).is_err() {
                self.event(&format!("{from} kept #{thread}"));
            }
        }
    }
    pub fn awaken(&mut self) {
        if !self.active() {
            return;
        }
        let answers: Vec<_> = self
            .outstanding()
            .filter(|q| {
                self.messages.iter().any(|m| {
                    m.thread == q.id
                        && m.request.kind == Kind::Answer
                        && m.request.to == q.from
                        && !m.held
                        && !m.delivered
                })
            })
            .map(|m| m.from.clone())
            .collect();
        for key in answers {
            if self.tasks[&key].status == Status::Waiting {
                self.tasks.get_mut(&key).unwrap().status = Status::Pending;
            }
        }
    }
    pub fn human(&mut self, to: &str, body: String, reply_to: u64) -> Result<()> {
        let kind = if reply_to == 0 {
            Kind::Note
        } else {
            Kind::Answer
        };
        self.send(
            HUMAN,
            Send {
                key: format!("human-{}", self.messages.len()),
                to: to.into(),
                kind,
                body,
                required: String::new(),
                reply_to,
                artifacts: vec![],
            },
        )?;
        self.awaken();
        Ok(())
    }
}
