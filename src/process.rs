use anyhow::{Context, Result, bail, ensure};
use std::{
    io::{Read, Write},
    os::unix::process::CommandExt,
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};
pub static STOP: std::sync::LazyLock<std::sync::Arc<AtomicBool>> =
    std::sync::LazyLock::new(|| std::sync::Arc::new(AtomicBool::new(false)));
pub fn stop() {
    STOP.store(true, Ordering::Relaxed)
}
pub fn stopped() -> bool {
    STOP.load(Ordering::Relaxed)
}
pub fn joined<T>(outcome: thread::Result<Result<T>>, role: &str) -> Result<T> {
    outcome.map_err(|_| anyhow::anyhow!("{role} interrupted"))?
}
pub struct Output {
    pub ok: bool,
    pub stdout: Vec<u8>,
    pub stderr: String,
}
pub fn invoke(cmd: &mut Command, input: &[u8], seconds: u64, cap: usize) -> Result<Output> {
    let mut child = cmd
        .process_group(0)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(Stdio::piped())
        .spawn()
        .with_context(|| format!("Cannot start {}", cmd.get_program().to_string_lossy()))?;
    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let data = input.to_vec();
    let writer = thread::spawn(move || stdin.write_all(&data));
    let reader = thread::spawn(move || bounded(stdout, cap));
    let errors = thread::spawn(move || bounded(stderr, 65536));
    let start = Instant::now();
    // A provider can exit while a helper still owns its pipe descriptors.
    // Never enter an unbounded join, even after the direct child has exited.
    let mut exited = None;
    loop {
        if stopped() || start.elapsed() > Duration::from_secs(seconds) {
            // A fresh process group belongs to this child and its descendants.
            unsafe {
                libc::kill(-(child.id() as i32), libc::SIGKILL);
            }
            let _ = child.wait();
            bail!("Interrupted or timed out")
        }
        if exited.is_none() {
            exited = child.try_wait()?;
        }
        if let Some(status) = exited
            && writer.is_finished()
            && reader.is_finished()
            && errors.is_finished()
        {
            let _ = writer.join();
            let stdout = reader.join().unwrap()?;
            let stderr = errors.join().unwrap()?;
            return Ok(Output {
                ok: status.success(),
                stdout,
                stderr: crate::model::clean(&String::from_utf8_lossy(&stderr)),
            });
        }
        thread::sleep(Duration::from_millis(8));
    }
}
fn bounded(mut file: impl Read, cap: usize) -> Result<Vec<u8>> {
    let mut output = vec![];
    file.by_ref()
        .take(cap as u64 + 1)
        .read_to_end(&mut output)?;
    if output.len() > cap {
        std::io::copy(&mut file, &mut std::io::sink())?;
    }
    ensure!(output.len() <= cap, "Output limit exceeded");
    Ok(output)
}
pub fn run(cmd: &mut Command, input: &[u8], seconds: u64) -> Result<String> {
    let out = invoke(cmd, input, seconds, 4 * 1024 * 1024)?;
    ensure!(
        out.ok,
        "{}",
        out.stderr.chars().take(500).collect::<String>()
    );
    Ok(String::from_utf8(out.stdout)?)
}
