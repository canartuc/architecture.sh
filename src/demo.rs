use crate::{model::*, state::*};
use anyhow::{Result, bail};

pub fn sample() -> Result<Run> {
    let p = Plan::new(
        "Markdown review brief".into(),
        "a".repeat(40),
        Settings::new(Cli::Claude),
        serde_json::from_str(include_str!("../examples/brief.json"))?,
    );
    Run::new("demo".into(), 1, p)
}
pub fn send(to: &str, key: &str, kind: Kind, body: &str, required: &str, reply_to: u64) -> Send {
    Send {
        to: to.into(),
        key: key.into(),
        kind,
        body: body.into(),
        required: required.into(),
        reply_to,
        artifacts: vec![],
    }
}
fn start(r: &mut Run) -> Result<()> {
    for job in r.ready().into_iter().take(2) {
        r.pending.push(job.clone());
        r.reserve(&job, &r.approval.clone(), &r.plan.base.clone())?;
    }
    Ok(())
}
fn finish(r: &mut Run, job: &str, text: &str) {
    let t = r.tasks.get_mut(job).unwrap();
    t.status = Status::Passed;
    t.result = hash(job)[..40].into();
    t.evidence = text.into();
    r.event(&format!("{job} · {text}"));
}
pub fn step(r: &mut Run) -> Result<()> {
    if !r.active() {
        bail!("Review and approve the current plan first");
    }
    match r.demo_step {
        0 => {
            start(r)?;
            finish(r, "design", "Template accepted");
            start(r)?;
        }
        1 => {
            r.send(
                "assemble",
                send(
                    "write",
                    "check",
                    Kind::Question,
                    "Where do checks without evidence go?",
                    "Section name",
                    0,
                ),
            )?;
            r.ack("write", &[1]);
        }
        2 => {
            r.send(
                "write",
                send(
                    "assemble",
                    "section",
                    Kind::Answer,
                    "Unchecked tasks under Open checks in REVIEW.md.",
                    "",
                    1,
                ),
            )?;
            r.ack("assemble", &[2]);
            r.resolve("assemble", 1)?;
            r.tasks.get_mut("assemble").unwrap().status = Status::Running;
            r.send(
                "write",
                send(
                    HUMAN,
                    "base",
                    Kind::Question,
                    "Should the summary compare against main or the last release?",
                    "Comparison base",
                    0,
                ),
            )?;
        }
        3 => {
            finish(r, "assemble", "Open tasks visible");
        }
        4 => {
            if r.tasks["write"].status != Status::Pending {
                bail!("Press ! and answer the question");
            }
            r.ack("write", &[4]);
            r.resolve("write", 3)?;
            finish(r, "write", "Citations linked");
            start(r)?;
        }
        5 => {
            finish(r, "inspect", "Claims verified");
            start(r)?;
        }
        6 => {
            r.block(
                "audit",
                "Missing evidence link. Press R to revise, then approve the fix.",
            );
        }
        7 => {
            finish(r, "audit", "Evidence link verified");
            start(r)?;
        }
        _ => {
            finish(r, "signoff", "All links verified");
            r.phase = Phase::Ready;
            r.summary = include_str!("../demo/REVIEW.md").into();
        }
    }
    r.demo_step += 1;
    Ok(())
}
