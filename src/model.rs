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
pub fn clean(s: &str) -> String {
    static SECRET: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r#"(?i)(?:(?-u:\b)bearer\s+|(?:password|api[_-]?key|token|secret)["']?\s*[:=]\s*|(?-u:\b)sk-|(?-u:\b)gh[pousr]_|(?-u:\b)github_pat_)(?:"[^"\n]*"|'[^'\n]*'|[^\s,;]+)"#).unwrap()
    });
    SECRET
        .replace_all(s, "[redacted]")
        .chars()
        .filter(|&c| {
            c == '\n'
                || (!c.is_control() && !matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
        })
        .collect()
}
pub fn public(s: &str) -> bool {
    let lowercase = s.to_lowercase();
    clean(s) == s
        && ![
            "<think",
            "<analysis",
            "private reasoning",
            "chain of thought",
            "-----begin ",
            "raw transcript",
        ]
        .iter()
        .any(|t| lowercase.contains(t))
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
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Part {
    pub id: String,
    pub slice: String,
    pub name: String,
    pub purpose: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub relation: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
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
}
#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Capabilities {
    pub version: String,
    pub models: BTreeMap<String, Vec<String>>,
    pub structured: bool,
    pub native_plan: bool,
}
impl Plan {
    pub fn inherit_preferences(&mut self, prior: &Plan) {
        self.template.clone_from(&prior.template);
        self.max_messages = prior.max_messages;
        self.max_turns = prior.max_turns;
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
            max_turns: 48,
            capabilities: BTreeMap::new(),
            original,
            planned_with: None,
        };
        p.sync();
        p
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
            .context("Unknown part")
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
        ensure!(
            [40, 64].contains(&self.base.len()) && self.base.bytes().all(|v| v.is_ascii_hexdigit()),
            "Invalid base revision"
        );
        ensure!(
            !p.plan.trim().is_empty()
                && (1..=24).contains(&p.parts.len())
                && (1..=48).contains(&p.jobs.len())
                && p.edges.len() <= 96,
            "Incomplete or oversized plan"
        );
        ensure!(
            serde_json::to_vec(self)?.len() <= 2_000_000
                && public(&serde_json::to_string(p)?)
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
        let mut seen: BTreeSet<String> = BTreeSet::new();
        for j in p.jobs.iter().filter(|j| j.writes) {
            for path in &j.paths {
                let folded = path.to_ascii_lowercase();
                ensure!(
                    seen.iter().all(|old| *old != folded
                        && !old.starts_with(&format!("{folded}/"))
                        && !folded.starts_with(&format!("{old}/"))),
                    "Overlapping writes at {path}"
                );
                seen.insert(folded);
            }
        }
        let mut done = BTreeSet::new();
        while done.len() < p.jobs.len() {
            let prev = done.len();
            for j in &p.jobs {
                if j.needs.iter().all(|n| done.contains(n)) {
                    done.insert(j.id.clone());
                }
            }
            ensure!(prev < done.len(), "Execution cycle");
        }
        // A reviewer must see the writer's commit, never an older copy of
        // the same path from the base tree. Apply this to shared reads too.
        for writer in p.jobs.iter().filter(|j| j.writes) {
            for other in p.jobs.iter().filter(|j| j.id != writer.id) {
                for path in other.paths.iter().chain(&other.references) {
                    if writer.paths.iter().any(|v| v.eq_ignore_ascii_case(path)) {
                        ensure!(
                            writer.paths.contains(path) && self.depends_on(&other.id, &writer.id),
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
                p.jobs
                    .iter()
                    .map(|j| {
                        format!(
                            "- {} {} · {} · after {:?} — {}",
                            j.id, j.role, j.cli, j.needs, j.task
                        )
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
        let mut s = format!(
            "{}\nBase {}\nArchitect {}\nRisks {:?}\nQuestions {:?}\nCross-provider sharing · architect, human and all assignments\nDenied routes {:?} · {} messages · {} turns\nEffective model/effort unknown until provider reports them.\n",
            self.feature,
            self.base,
            self.architect.label(),
            p.risks,
            p.questions,
            self.denied,
            self.max_messages,
            self.max_turns
        );
        if let Some(record) = &self.planned_with {
            s += &format!(
                "Planner requested {} · reported {} · {} reported tokens\n",
                record.requested.label(),
                record.reported,
                record.tokens
            );
        }
        for (cli, caps) in &self.capabilities {
            s += &format!(
                "{cli} · {} · structured {}\n",
                caps.version, caps.structured
            );
        }
        for part in &p.parts {
            s += &format!(
                "Part {} · {} / {} · {}\n",
                part.id, part.slice, part.name, part.purpose
            );
        }
        for edge in &p.edges {
            s += &format!("{} → {} · {}\n", edge.from, edge.to, edge.relation);
        }
        for j in &p.jobs {
            let enabled: Vec<_> = self.skills[&j.part]
                .iter()
                .filter(|s| s.enabled)
                .map(|s| &s.name)
                .collect();
            s += &format!(
                "\n{} / {} · {} · {} · {}\n{}\nScope {:?} · read references {:?} · after {:?}\nOutputs {:?}\nChecks {:?}\nSkills {:?}\n",
                j.part,
                j.id,
                j.role,
                self.settings[&j.id].label(),
                if j.writes { "write" } else { "read" },
                j.task,
                j.paths,
                j.references,
                j.needs,
                j.outputs,
                j.checks,
                enabled
            );
        }
        s
    }
}
