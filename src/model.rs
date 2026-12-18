use crate::options::{Alternative, Origin};
use anyhow::{Context, Result, bail, ensure};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::LazyLock;

pub const LICENSE: &str = include_str!("../LICENSE");
pub const TEMPLATE: &str = include_str!("../templates/plan.md");
pub const HUMAN: &str = "human";
pub const LEAD: &str = "architect";
pub fn hash(bytes: impl AsRef<[u8]>) -> String {
    format!("{:x}", Sha256::digest(bytes.as_ref()))
}
/// An identity for a new request. It names the options and then the plan.
pub fn fresh_id(feature: &str) -> String {
    hash(format!(
        "{feature}-{}-{:?}",
        std::process::id(),
        std::time::SystemTime::now()
    ))[..12]
        .to_string()
}
pub fn clean(s: &str) -> String {
    static SECRET: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r#"(?i)(?:(?-u:\b)bearer\s+|(?:password|api[_-]?key|token|secret)["']?\s*[:=]\s*|(?-u:\b)sk-|(?-u:\b)gh[pousr]_|(?-u:\b)github_pat_)(?:"[^"\n]*"|'[^'\n]*'|[^\s,;]+)"#).unwrap()
    });
    // Bidirectional overrides reorder what a reviewer sees. Tag characters and
    // supplementary variation selectors are invisible and can carry hidden text.
    SECRET
        .replace_all(s, "[redacted]")
        .chars()
        .filter(|&c| visible(c))
        .collect()
}
fn visible(c: char) -> bool {
    c == '\n'
        || (!c.is_control()
            && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'|'\u{e0000}'..='\u{e0fff}'))
}
/// Text for a terminal. `clean` removes tabs with the other controls, so keep
/// indentation as spaces.
pub fn printable(s: &str) -> String {
    clean(&s.replace('\t', "    "))
}
pub fn public(s: &str) -> bool {
    flaw(s).is_empty()
}
/// What keeps a text from being public. Empty for a public text. The answer
/// names the kind of content and never repeats it.
pub fn flaw(s: &str) -> &'static str {
    let lowercase = s.to_lowercase();
    let markers = [
        "<think",
        "<analysis",
        "private reasoning",
        "chain of thought",
        "-----begin ",
        "raw transcript",
    ];
    if markers.iter().any(|t| lowercase.contains(t)) {
        "a marker of hidden reasoning, a key block or a raw transcript"
    } else if !s.chars().all(visible) {
        "a tab, another control character or an invisible character"
    } else if clean(s) != s {
        "a value that looks like a secret"
    } else {
        ""
    }
}
/// Check every string of a value as written. JSON escapes would hide control
/// characters from `public`.
pub fn public_strings(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::String(s) => public(s),
        serde_json::Value::Array(list) => list.iter().all(public_strings),
        serde_json::Value::Object(map) => map.values().all(public_strings),
        _ => true,
    }
}
/// A budget that fits most plans: a turn for each assignment, one to dispatch
/// it and one to spare.
pub fn default_turns(jobs: usize) -> u32 {
    jobs.saturating_mul(3).clamp(48, 256) as u32
}
/// Preserve indentation, but never send a partial or sanitized copy for replacement.
pub fn shareable_file(text: &str) -> bool {
    public(&text.replace("\r\n", "\n").replace('\t', " "))
}
pub fn id(s: &str) -> bool {
    !s.is_empty()
        && !s.starts_with('-')
        && s.len() <= 48
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
}
pub fn safe_path(path: &str) -> bool {
    path.len() <= 240
        && path.split('/').all(|c| {
            !c.is_empty()
                && c != "."
                && c != ".."
                && !c.starts_with('-')
                && ![
                    ".git",
                    ".env",
                    ".claude",
                    ".codex",
                    ".ssh",
                    ".gnupg",
                    ".npmrc",
                    ".netrc",
                    ".architecture",
                ]
                .iter()
                .any(|p| c.to_lowercase().starts_with(p))
                && c.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-@+".contains(&b))
        })
        && ![
            ".key",
            ".pem",
            ".p12",
            ".pfx",
            "id_ed25519",
            "id_ecdsa",
            "id_dsa",
            "id_rsa",
            "credentials.json",
            "auth.json",
        ]
        .iter()
        .any(|e| path.to_lowercase().ends_with(e))
}
#[derive(
    Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq, PartialOrd, Ord,
)]
#[serde(rename_all = "lowercase")]
pub enum Cli {
    Claude,
    Codex,
}
impl Cli {
    pub fn bin(self) -> &'static str {
        match self {
            Self::Claude => "claude",
            Self::Codex => "codex",
        }
    }
    pub fn other(self) -> Self {
        match self {
            Self::Claude => Self::Codex,
            Self::Codex => Self::Claude,
        }
    }
}
impl fmt::Display for Cli {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Claude => "Claude Code",
            Self::Codex => "Codex",
        })
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub cli: Cli,
    pub model: String,
    pub effort: String,
}
impl Settings {
    pub fn new(cli: Cli) -> Self {
        Self {
            cli,
            model: "default".into(),
            effort: "default".into(),
        }
    }
    pub fn label(&self) -> String {
        format!("{} / {} / {}", self.cli, self.model, self.effort)
    }
    pub fn check_report(&self, reported: &str) -> Result<()> {
        if let Some((model, effort)) = reported.split_once(" / ") {
            let exact = self.cli == Cli::Codex || self.model.starts_with("claude-");
            ensure!(
                self.model == "default" || !exact || model == self.model,
                "Provider changed the requested model"
            );
            ensure!(
                self.effort == "default" || effort == "unknown" || self.effort == effort,
                "Provider changed the requested effort"
            );
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Skill {
    pub name: String,
    pub text: String,
    pub enabled: bool,
}
pub fn skills() -> Vec<Skill> {
    [
        ("Release It!", include_str!("../demo/skills/release-it.md")),
        (
            "Tracer Bullets",
            include_str!("../demo/skills/tracer-bullets.md"),
        ),
    ]
    .into_iter()
    .map(|(name, text)| Skill {
        name: name.into(),
        text: text.into(),
        enabled: true,
    })
    .collect()
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub id: String,
    pub slice: String,
    pub name: String,
    pub purpose: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub relation: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Job {
    pub id: String,
    pub part: String,
    pub role: String,
    pub cli: Cli,
    pub task: String,
    pub writes: bool,
    pub paths: Vec<String>,
    pub references: Vec<String>,
    pub outputs: Vec<String>,
    pub checks: Vec<String>,
    pub needs: Vec<String>,
}
impl Job {
    /// What the job does to its files, in words.
    pub fn scope(&self) -> String {
        let verb = if self.writes { "writes" } else { "reads" };
        format!("{verb} {}", self.paths.join(", "))
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Proposal {
    pub plan: String,
    pub risks: Vec<String>,
    pub questions: Vec<String>,
    pub parts: Vec<Part>,
    pub edges: Vec<Edge>,
    pub jobs: Vec<Job>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanningRecord {
    pub requested: Settings,
    pub reported: String,
    pub tokens: u64,
    pub session: String,
    pub base: String,
    /// What the app changed in the reply of the architect, for the review.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub repairs: Vec<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangeRequest {
    pub text: String,
    pub part: Option<String>,
    pub assignment: Option<String>,
}
impl ChangeRequest {
    pub fn new(text: &str, focus: Option<&Job>) -> Result<Self> {
        let text = text.trim();
        ensure!(!text.is_empty(), "Describe your requested changes");
        ensure!(
            text.len() <= 4096 && public(text),
            "Sensitive or oversized change request"
        );
        Ok(Self {
            text: text.into(),
            part: focus.map(|j| j.part.clone()),
            assignment: focus.map(|j| j.id.clone()),
        })
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Plan {
    pub feature: String,
    pub base: String,
    pub architect: Settings,
    pub proposal: Proposal,
    pub template: String,
    pub settings: BTreeMap<String, Settings>,
    pub skills: BTreeMap<String, Vec<Skill>>,
    pub denied: Vec<[String; 2]>,
    pub max_messages: usize,
    pub max_turns: u32,
    pub capabilities: BTreeMap<Cli, Capabilities>,
    pub original: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub planned_with: Option<PlanningRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change_request: Option<ChangeRequest>,
    /// The architecture that the human chose from three options.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub option: Option<Alternative>,
}
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Capabilities {
    pub version: String,
    pub models: BTreeMap<String, Vec<String>>,
    pub structured: bool,
    pub native_plan: bool,
}
impl Proposal {
    /// The step number of a job, or 0 for an ID that the plan does not have.
    pub fn number(&self, id: &str) -> usize {
        let order = self.sequence();
        let at = order.iter().position(|&i| self.jobs[i].id == id);
        at.map_or(0, |n| n + 1)
    }
    /// An agent in words: you, the architect, or a step with its number.
    pub fn who(&self, key: &str) -> String {
        match key {
            HUMAN => "you".into(),
            LEAD => "the architect".into(),
            _ => format!("step {}", self.number(key)),
        }
    }
    /// The routes that the plan closes, in words.
    pub fn routes(&self, denied: &[[String; 2]]) -> Vec<String> {
        let route = |r: &[String; 2]| format!("{} → {}", self.who(&r[0]), self.who(&r[1]));
        denied.iter().map(route).collect()
    }
    /// The name of a part, or the ID when the plan does not have the part.
    pub fn named(&self, id: &str) -> String {
        let part = self.parts.iter().find(|v| v.id == id);
        part.map_or_else(|| id.to_string(), |v| v.name.clone())
    }
    /// The jobs in the order of the work, as indexes. Each job comes after
    /// its prerequisites, and the order of the proposal decides the rest.
    /// The place of a job in this list is its step number on the screen.
    pub fn sequence(&self) -> Vec<usize> {
        let count = self.jobs.len();
        let at = |id: &String| self.jobs.iter().position(|j| j.id == *id);
        let mut placed = vec![false; count];
        let mut order = Vec::with_capacity(count);
        while order.len() < count {
            let free = |i: &usize| !placed[*i];
            let ready = |i: &usize| {
                let mut needs = self.jobs[*i].needs.iter();
                needs.all(|need| at(need).is_some_and(|k| placed[k]))
            };
            // A cycle has no order. Validation refuses such a plan, and the
            // jobs that are left keep the order of the proposal.
            let next = (0..count).find(|i| free(i) && ready(i));
            let next = next.or_else(|| (0..count).find(free)).unwrap();
            placed[next] = true;
            order.push(next);
        }
        order
    }
    /// Give a job that has the ID of a part an ID of its own. An architect
    /// that plans a chosen option keeps its part IDs, and a small model then
    /// names the job of a part after it. The two lists never mix in a reply,
    /// so the repair needs no guess. Only a first plan gets it, because a
    /// later revision refers to the job IDs. Returns a note for each change.
    pub fn untangle(&mut self) -> Vec<String> {
        let parts: BTreeSet<_> = self.parts.iter().map(|p| p.id.to_lowercase()).collect();
        let mut renamed = BTreeMap::new();
        for job in &mut self.jobs {
            if parts.contains(&job.id.to_lowercase()) {
                let new = format!("{}-job", job.id);
                renamed.insert(std::mem::replace(&mut job.id, new.clone()), new);
            }
        }
        for need in self.jobs.iter_mut().flat_map(|j| &mut j.needs) {
            if let Some(new) = renamed.get(need) {
                need.clone_from(new);
            }
        }
        let note = |(old, new)| format!("job {old} is now {new}, because a part has the ID {old}");
        renamed.iter().map(note).collect()
    }
    /// True when a job waits for another, directly or through other jobs.
    fn waits(&self, job: &str, upstream: &str) -> bool {
        let mut todo = vec![job];
        let mut seen = BTreeSet::new();
        while let Some(key) = todo.pop() {
            if key == upstream {
                return true;
            }
            if seen.insert(key) {
                let jobs = self.jobs.iter().filter(|j| j.id == key);
                todo.extend(jobs.flat_map(|j| &j.needs).map(String::as_str));
            }
        }
        false
    }
    /// A job that reads a file of a writer and has no order with that writer.
    fn unordered(&self) -> Option<(String, String, String)> {
        for writer in self.jobs.iter().filter(|j| j.writes) {
            for reader in self.jobs.iter().filter(|j| j.id != writer.id) {
                let (r, w) = (&reader.id, &writer.id);
                let free = !self.waits(r, w) && !self.waits(w, r);
                let mut read = reader.paths.iter().chain(&reader.references);
                if let Some(path) = read.find(|p| free && writer.paths.contains(p)) {
                    return Some((r.clone(), w.clone(), path.clone()));
                }
            }
        }
        None
    }
    /// Make a job wait for the writer of each file that it reads, when the
    /// two have no order. The validator requires an order and names this one
    /// as the repair. A job that the writer waits for stays as it is: it
    /// reads the file before the change. Returns a note for each change.
    pub fn order(&mut self) -> Vec<String> {
        let mut notes = vec![];
        while let Some((reader, writer, path)) = self.unordered() {
            notes.push(format!(
                "{reader} waits for {writer}, because it reads {path}"
            ));
            let job = self.jobs.iter_mut().find(|j| j.id == reader);
            job.unwrap().needs.push(writer);
        }
        notes
    }
    /// Leave out each part of the chosen option that the architect listed
    /// with no work, and each relationship of a part of the option that the
    /// plan does not hold. A plan holds only parts with an assignment, and a
    /// paid reply is not refused for a part that has none. `Plan::chosen`
    /// names the parts that the plan leaves out.
    pub fn trim(&mut self, chosen: &Alternative) {
        let named = |key: &String| chosen.parts.iter().any(|c| c.id == *key);
        let works = |key: &String| self.jobs.iter().any(|j| j.part == *key);
        self.parts.retain(|p| !named(&p.id) || works(&p.id));
        let held = |key: &String| self.parts.iter().any(|p| p.id == *key);
        let stays = |key: &String| held(key) || !named(key);
        self.edges.retain(|e| stays(&e.from) && stays(&e.to));
    }
}
impl Plan {
    /// The fewest turns that can finish the plan, or nothing for a cycle.
    /// Each assignment takes a turn. The architect dispatches at most two
    /// per turn, never ahead of a prerequisite, then summarizes once.
    fn least_turns(&self) -> Option<u32> {
        let jobs = &self.proposal.jobs;
        // The longest chain of prerequisites that ends at each assignment.
        let mut depth: BTreeMap<&str, u32> = BTreeMap::new();
        while depth.len() < jobs.len() {
            let prev = depth.len();
            for j in jobs {
                let mut needs = j.needs.iter().map(|n| depth.get(n.as_str()));
                if let Some(below) = needs.try_fold(0, |deep, d| Some(deep.max(*d?))) {
                    depth.insert(&j.id, below + 1);
                }
            }
            if prev == depth.len() {
                return None;
            }
        }
        let waves = depth.values().copied().max().unwrap_or(0);
        let waves = waves.max(jobs.len().div_ceil(2) as u32);
        Some(jobs.len() as u32 + waves + 1)
    }
    pub fn inherit_preferences(&mut self, prior: &Plan) {
        self.template.clone_from(&prior.template);
        // The human chose the architecture. A revision by the architect
        // changes the work for it and keeps the choice.
        self.option.clone_from(&prior.option);
        self.max_messages = prior.max_messages;
        // A default follows the size of the plan. An explicit budget stays
        // while it still covers the plan, so a larger revision can be saved.
        if prior.max_turns != default_turns(prior.proposal.jobs.len())
            && self.least_turns().is_some_and(|n| prior.max_turns >= n)
        {
            self.max_turns = prior.max_turns;
        }
        self.denied = prior
            .denied
            .iter()
            .filter(|[a, b]| self.person(a) && self.person(b))
            .cloned()
            .collect();
        for (part, skills) in &mut self.skills {
            if let Some(saved) = prior.skills.get(part) {
                skills.clone_from(saved);
            }
        }
        for (id, settings) in &mut self.settings {
            if let Some(saved) = prior.settings.get(id)
                && saved.cli == settings.cli
            {
                settings.clone_from(saved);
            }
        }
    }
    pub fn new(feature: String, base: String, architect: Settings, proposal: Proposal) -> Self {
        let original = proposal.plan.clone();
        let max_turns = default_turns(proposal.jobs.len());
        let mut p = Self {
            feature,
            base,
            architect,
            proposal,
            template: TEMPLATE.into(),
            settings: BTreeMap::new(),
            skills: BTreeMap::new(),
            denied: vec![],
            max_messages: 48,
            max_turns,
            capabilities: BTreeMap::new(),
            original,
            planned_with: None,
            change_request: None,
            option: None,
        };
        p.sync();
        p
    }
    /// The chosen architecture and how this plan differs from it. An option
    /// is a sketch and a plan holds work, so the two can differ: two parts of
    /// one file get one writer, and a reviewer can be a part of its own. The
    /// human sees each difference before approval.
    pub fn chosen(&self) -> Option<String> {
        let option = self.option.as_ref()?;
        let parts = &self.proposal.parts;
        let idle: Vec<_> = option
            .parts
            .iter()
            .filter(|c| c.state != Origin::Existing && !parts.iter().any(|p| p.id == c.id))
            .map(|c| c.name.as_str())
            .collect();
        let added: Vec<_> = parts
            .iter()
            .filter(|p| !option.parts.iter().any(|c| c.id == p.id))
            .map(|p| p.name.as_str())
            .collect();
        let mut text = option.text();
        if !idle.is_empty() {
            text += &format!("\nParts with no work in this plan · {}", idle.join(", "));
        }
        if !added.is_empty() {
            let id = &option.id;
            text += &format!(
                "\nParts that option {id} does not have · {}",
                added.join(", ")
            );
        }
        Some(text)
    }
    pub fn sync(&mut self) {
        self.skills
            .retain(|k, _| self.proposal.parts.iter().any(|p| p.id == *k));
        self.settings
            .retain(|k, _| self.proposal.jobs.iter().any(|j| j.id == *k));
        for p in &self.proposal.parts {
            self.skills.entry(p.id.clone()).or_insert_with(skills);
        }
        for j in &self.proposal.jobs {
            let s = self
                .settings
                .entry(j.id.clone())
                .or_insert_with(|| Settings::new(j.cli));
            if s.cli != j.cli {
                *s = Settings::new(j.cli);
            }
        }
    }
    pub fn job(&self, key: &str) -> Result<&Job> {
        self.proposal
            .jobs
            .iter()
            .find(|j| j.id == key)
            .context("Unknown assignment")
    }
    pub fn part(&self, key: &str) -> Result<&Part> {
        self.proposal
            .parts
            .iter()
            .find(|p| p.id == key)
            .with_context(|| format!("Unknown part {key}"))
    }
    pub fn person(&self, key: &str) -> bool {
        matches!(key, LEAD | HUMAN) || self.job(key).is_ok()
    }
    pub fn route(&self, a: &str, b: &str) -> bool {
        a != b
            && self.person(a)
            && self.person(b)
            && !self.denied.iter().any(|r| r[0] == a && r[1] == b)
    }
    pub fn depends_on(&self, assignment: &str, upstream: &str) -> bool {
        let mut todo = vec![assignment];
        let mut seen = BTreeSet::new();
        while let Some(k) = todo.pop() {
            if k == upstream {
                return true;
            }
            if seen.insert(k) {
                todo.extend(self.job(k).unwrap().needs.iter().map(String::as_str));
            }
        }
        false
    }
    pub fn validate(&self) -> Result<()> {
        let p = &self.proposal;
        ensure!(!self.template.trim().is_empty(), "Empty template");
        ensure!(
            !self.feature.trim().is_empty() && self.feature.len() <= 4096 && public(&self.feature),
            "Enter a feature without secrets"
        );
        if let Some(request) = &self.change_request {
            ChangeRequest::new(&request.text, None)?;
            ensure!(
                request.part.as_deref().is_none_or(id)
                    && request.assignment.as_deref().is_none_or(id),
                "Invalid revision target"
            );
        }
        if let Some(chosen) = &self.option {
            chosen.validate()?;
            ensure!(
                public_strings(&serde_json::to_value(chosen)?),
                "Sensitive text in the chosen architecture"
            );
        }
        ensure!(
            [40, 64].contains(&self.base.len()) && self.base.bytes().all(|v| v.is_ascii_hexdigit()),
            "Invalid base revision"
        );
        ensure!(
            !p.plan.trim().is_empty()
                && (1..=24).contains(&p.parts.len())
                && (1..=48).contains(&p.jobs.len())
                && p.edges.len() <= 96
                // An answer travels with its question in one change request.
                && p.questions.iter().all(|q| q.len() <= 2048),
            "Incomplete or oversized plan"
        );
        ensure!(
            serde_json::to_vec(self)?.len() <= 2_000_000
                && public(&serde_json::to_string(p)?)
                && public_strings(&serde_json::to_value(p)?)
                && public(&self.original)
                && public(&p.plan),
            "Oversized or sensitive proposal"
        );
        ensure!(
            (1..=256).contains(&self.max_messages) && (1..=256).contains(&self.max_turns),
            "Budget outside 1–256"
        );
        let mut ids = BTreeSet::from([LEAD.to_owned(), HUMAN.to_owned()]);
        for part in &p.parts {
            ensure!(
                id(&part.id)
                    && ids.insert(part.id.to_ascii_lowercase())
                    && !part.name.trim().is_empty()
                    && !part.slice.trim().is_empty()
                    && !part.purpose.trim().is_empty()
                    && p.jobs.iter().any(|j| j.part == part.id),
                "Duplicate, incomplete or unassigned part {}",
                part.id
            );
            let list = self.skills.get(&part.id).context("Missing skill list")?;
            ensure!(
                list.len() >= 2
                    && list[0].name == "Release It!"
                    && list[1].name == "Tracer Bullets"
                    && list[0].text == include_str!("../demo/skills/release-it.md")
                    && list[1].text == include_str!("../demo/skills/tracer-bullets.md"),
                "Keep the two default skills, disable if needed"
            );
            let mut names = BTreeSet::new();
            for s in list {
                ensure!(
                    names.insert(s.name.trim().to_lowercase())
                        && !s.name.trim().is_empty()
                        && !s.text.is_empty()
                        && s.text.len() <= 65536
                        && public(&s.name)
                        && clean(&s.text) == s.text,
                    "Invalid/duplicate skill {}",
                    s.name
                );
            }
        }
        for e in &p.edges {
            self.part(&e.from)?;
            self.part(&e.to)?;
            ensure!(!e.relation.trim().is_empty(), "Missing relationship");
        }
        for j in &p.jobs {
            self.part(&j.part)?;
            ensure!(
                !ids.contains(&j.id.to_ascii_lowercase()),
                "The ID {} names two things. Each part and each job needs an ID of its own, and architect and human are taken",
                j.id
            );
            ensure!(
                id(&j.id)
                    && ids.insert(j.id.to_ascii_lowercase())
                    && !j.role.trim().is_empty()
                    && !j.task.trim().is_empty()
                    && !j.outputs.is_empty()
                    && !j.checks.is_empty()
                    && j.outputs
                        .iter()
                        .chain(&j.checks)
                        .all(|s| !s.trim().is_empty()),
                "Invalid assignment {}",
                j.id
            );
            ensure!(
                !j.paths.is_empty() && j.paths.iter().chain(&j.references).all(|p| safe_path(p)),
                "Unsafe or empty scope for {}",
                j.id
            );
            ensure!(
                self.settings.get(&j.id).is_some_and(|s| s.cli == j.cli),
                "Provider mismatch"
            );
            ensure!(
                j.needs.iter().collect::<BTreeSet<_>>().len() == j.needs.len(),
                "Duplicate dependency"
            );
            for parent in &j.needs {
                self.job(parent)?;
            }
        }
        // The path of each writer, with the job that writes there.
        let mut seen: BTreeMap<String, &str> = BTreeMap::new();
        for j in p.jobs.iter().filter(|j| j.writes) {
            for path in &j.paths {
                let folded = path.to_ascii_lowercase();
                let inside = |a: &str, b: &str| a == b || a.starts_with(&format!("{b}/"));
                let clash = |old: &&String| inside(old, &folded) || inside(&folded, old);
                if let Some(other) = seen.keys().find(clash).map(|old| seen[old]) {
                    let now = &j.id;
                    bail!(
                        "Overlapping writes at {path}. The jobs {other} and {now} both write there, and each file has one writer"
                    );
                }
                seen.insert(folded, &j.id);
            }
        }
        let needed = self.least_turns().context("Execution cycle")?;
        ensure!(
            self.max_turns >= needed,
            "This plan needs at least {needed} turns. Raise max_turns from {}.",
            self.max_turns
        );
        // A job that reads a path which another job writes needs an order
        // with that writer. After the writer, it sees the writer's commit.
        // When the writer waits for it, it reads the copy of the base tree,
        // and the plan says so. With no order, a reviewer could take an
        // older copy for the change.
        for writer in p.jobs.iter().filter(|j| j.writes) {
            for other in p.jobs.iter().filter(|j| j.id != writer.id) {
                for path in other.paths.iter().chain(&other.references) {
                    if writer.paths.iter().any(|v| v.eq_ignore_ascii_case(path)) {
                        let (a, b) = (&other.id, &writer.id);
                        let ordered = self.depends_on(a, b) || self.depends_on(b, a);
                        ensure!(
                            writer.paths.contains(path) && ordered,
                            "{} needs {} before reading {path}. Match the exact path and add a dependency.",
                            other.id,
                            writer.id
                        );
                    }
                }
            }
        }
        for [a, b] in &self.denied {
            ensure!(self.person(a) && self.person(b), "Unknown message endpoint");
        }
        for s in self.settings.values().chain([&self.architect]) {
            let defaults = s.model == "default" && s.effort == "default";
            let supported = self
                .capabilities
                .get(&s.cli)
                .and_then(|c| c.models.get(&s.model))
                .is_some_and(|efforts| s.effort == "default" || efforts.contains(&s.effort));
            ensure!(
                defaults || supported,
                "Unverified model/effort: {}",
                s.label()
            );
        }
        self.render()?;
        Ok(())
    }
    pub fn render(&self) -> Result<String> {
        let p = &self.proposal;
        let fields = BTreeMap::from([
            ("feature", self.feature.clone()),
            ("architect", self.architect.label()),
            ("decision", p.plan.clone()),
            (
                "parts",
                p.parts
                    .iter()
                    .map(|v| format!("- {} / {} — {}", v.slice, v.name, v.purpose))
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
            (
                "steps",
                (p.sequence().iter().enumerate())
                    .map(|(n, &i)| {
                        let j = &p.jobs[i];
                        format!("{}. {} — {} · {}", n + 1, j.task, j.cli, j.scope())
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
            (
                "checks",
                p.jobs
                    .iter()
                    .flat_map(|j| &j.checks)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
            ("questions", p.questions.join("\n")),
        ]);
        ensure!(
            self.template.len() <= 32768 && public(&self.template),
            "Unsafe or large template"
        );
        let mut out = String::new();
        let mut it = self.template.chars().peekable();
        while let Some(c) = it.next() {
            match c {
                '{' | '}' if it.peek() == Some(&c) => {
                    out.push(c);
                    it.next();
                }
                '{' => {
                    let mut key = String::new();
                    loop {
                        let ch = it.next().context("Unclosed placeholder")?;
                        if ch == '}' {
                            break;
                        }
                        key.push(ch);
                    }
                    out.push_str(
                        fields
                            .get(key.as_str())
                            .with_context(|| format!("Unknown placeholder {key}"))?,
                    );
                }
                '}' => bail!("Unmatched closing brace"),
                _ => out.push(c),
            }
        }
        Ok(out)
    }
    pub fn summary(&self) -> String {
        let p = &self.proposal;
        let order = p.sequence();
        let number = |id: &String| p.number(id);
        let named = |id: &String| p.named(id);
        // What a human reads first comes first: the request, the open
        // questions and the steps. The limits and the providers come last.
        let mut s = format!("{}\n", self.feature);
        if let Some(request) = &self.change_request {
            let focus = request.assignment.as_ref();
            let focus = focus.map_or("whole plan".into(), |id| format!("step {}", number(id)));
            s += &format!("Change request · {focus} · {}\n", request.text);
        }
        if let Some(text) = self.chosen() {
            s += &format!("\nArchitecture {text}\n");
        }
        let list = |title: &str, items: &[String]| match items {
            [] => String::new(),
            _ => format!("\n## {title}\n- {}\n", items.join("\n- ")),
        };
        s += &list("Open questions", &p.questions);
        s += "\n## Steps\n";
        for (n, &i) in order.iter().enumerate() {
            let j = &p.jobs[i];
            let enabled: Vec<_> = self.skills[&j.part]
                .iter()
                .filter(|s| s.enabled)
                .map(|s| s.name.as_str())
                .collect();
            let after: Vec<_> = j.needs.iter().map(|id| number(id).to_string()).collect();
            s += &format!(
                "{}. {}\n   {} · {} · {}\n   {} {} · ID {}\n",
                n + 1,
                j.task,
                named(&j.part),
                j.role,
                self.settings[&j.id].label(),
                ["Reads", "Writes"][j.writes as usize],
                j.paths.join(", "),
                j.id
            );
            for (label, text) in [
                ("Reads also", j.references.join(", ")),
                (
                    ["Starts after step", "Starts after steps"][(after.len() > 1) as usize],
                    after.join(", "),
                ),
                ("Delivers", j.outputs.join(", ")),
                ("Checks", j.checks.join(" · ")),
                ("Skills", enabled.join(", ")),
            ] {
                if !text.is_empty() {
                    s += &format!("   {label} {text}\n");
                }
            }
        }
        s += &list("Risks", &p.risks);
        s += "\n## Parts\n";
        for part in &p.parts {
            s += &format!("- {} / {} — {}\n", part.slice, part.name, part.purpose);
        }
        if !p.edges.is_empty() {
            s += "\n## Relationships\n";
        }
        for edge in &p.edges {
            let (from, to) = (named(&edge.from), named(&edge.to));
            s += &format!("- {from} → {to} · {}\n", edge.relation);
        }
        s += &format!(
            "\n## Limits and providers\nGit base {}\nArchitect {}\nLimits · {} turns · {} messages\n",
            self.base,
            self.architect.label(),
            self.max_turns,
            self.max_messages
        );
        if self.denied.is_empty() {
            s += "Messages · the architect, you and each step can write to each other\n";
        } else {
            let routes = p.routes(&self.denied).join(", ");
            s += &format!("Messages · closed routes · {routes}\n");
        }
        s += "A provider reports its model and effort after a turn.\n";
        if let Some(record) = &self.planned_with {
            s += &format!(
                "Planned with {} · the provider reported {} · {} tokens\n",
                record.requested.label(),
                record.reported,
                record.tokens
            );
            for repair in &record.repairs {
                s += &format!("Changed by the app · {repair}\n");
            }
        }
        for (cli, caps) in &self.capabilities {
            let structured = ["no", "yes"][caps.structured as usize];
            s += &format!(
                "{cli} · {} · structured replies: {structured}\n",
                caps.version
            );
        }
        s
    }
}
