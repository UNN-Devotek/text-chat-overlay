use super::*;
use crate::ipc::types::{ChatSpan, Code, Probe, UpdateBody};
use std::time::Instant;

fn enabled() -> bool {
    static ACTIVE: OnceLock<bool> = OnceLock::new();
    *ACTIVE.get_or_init(|| env::var_os("TCO_PROFILE_LOCAL").is_some_and(|v| v == "1"))
}

fn append(event: impl serde::Serialize) -> io::Result<()> {
    let sink = LOGGER
        .get()
        .ok_or(io::ErrorKind::NotFound)?
        .file
        .lock()
        .map_err(|_| io::ErrorKind::Other)?;
    let path = sink.path.with_file_name("performance.jsonl");
    drop(sink);
    let mut line = serde_json::to_vec(&event)?;
    line.push(b'\n');
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?
        .write_all(&line)
}

pub fn probe(input: Probe) -> Result<f64, Code> {
    static START: OnceLock<Instant> = OnceLock::new();
    if !enabled() {
        return Err(Code::Denied);
    }
    let now = START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0;
    append(input).map_err(|_| Code::Unavailable)?;
    Ok(now)
}

pub fn receive(body: &mut UpdateBody) {
    if let UpdateBody::Snapshot { state, .. } = body {
        state.build.profiling = enabled();
    }
    let UpdateBody::Feed { append: rows, .. } = body else {
        return;
    };
    if !enabled() {
        return;
    }
    let Ok(time) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return;
    };
    for row in rows {
        let [ChatSpan::Text { value }] = row.spans.as_slice() else {
            continue;
        };
        let Some(sequence) = sequence(value) else {
            continue;
        };
        let event = serde_json::json!({
            "mark": "receive", "time": time.as_secs_f64() * 1000.0,
            "last": row.key, "sequence": sequence
        });
        if append(event).is_err() {
            log::warn!("performance_capture_failed");
        }
    }
}

fn sequence(text: &str) -> Option<u32> {
    let digits = text.strip_prefix("TCO-")?.strip_suffix(&"x".repeat(54))?;
    (digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_digit()))
        .then(|| digits.parse().ok())?
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_numbered_fixture_rows() {
        assert_eq!(
            super::sequence(&format!("TCO-000151{}", "x".repeat(54))),
            Some(151)
        );
        assert_eq!(super::sequence("TCO-000151 other text"), None);
    }
}
