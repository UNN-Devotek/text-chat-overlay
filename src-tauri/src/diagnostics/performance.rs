use super::*;
use crate::ipc::types::{ChatSpan, Code, Mark, Probe, UpdateBody};
use std::time::Instant;

fn enabled() -> bool {
    static ACTIVE: OnceLock<bool> = OnceLock::new();
    *ACTIVE.get_or_init(|| env::var_os("TCO_PROFILE_LOCAL").is_some_and(|v| v == "1"))
}

static EVENTS: Mutex<Vec<serde_json::Value>> = Mutex::new(Vec::new());

fn now() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
}

fn flush(events: &mut Vec<serde_json::Value>) -> io::Result<()> {
    let sink = LOGGER
        .get()
        .ok_or(io::ErrorKind::NotFound)?
        .file
        .lock()
        .map_err(|_| io::ErrorKind::Other)?;
    let path = sink.path.with_file_name("performance.jsonl");
    drop(sink);
    let mut file = io::BufWriter::new(OpenOptions::new().create(true).append(true).open(path)?);
    for event in events.iter() {
        serde_json::to_writer(&mut file, event)?;
        file.write_all(b"\n")?;
    }
    file.flush()?;
    events.clear();
    Ok(())
}

pub fn probe(input: Probe) -> Result<f64, Code> {
    if !enabled() {
        return Err(Code::Denied);
    }
    let host = now();
    let mut events = EVENTS.lock().map_err(|_| Code::Unavailable)?;
    if input.mark == Mark::Sync && input.count == 0 {
        static WALL: OnceLock<()> = OnceLock::new();
        if WALL.get().is_none() {
            let wall = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(|_| Code::Unavailable)?;
            events.push(
                serde_json::json!({"mark":"wall", "time":now(), "unix":wall.as_secs_f64()*1000.0}),
            );
            WALL.get_or_init(|| ());
        }
        events.push(serde_json::json!({"mark":"host", "time":host}));
    } else {
        let sync = input.mark == Mark::Sync;
        events.push(serde_json::json!(input));
        if sync {
            flush(&mut events).map_err(|_| Code::Unavailable)?;
        }
    }
    Ok(host)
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
    let time = now();
    let Ok(mut events) = EVENTS.lock() else {
        log::warn!("performance_capture_failed");
        return;
    };
    for row in rows {
        let [ChatSpan::Text { value, .. }] = row.spans.as_slice() else {
            continue;
        };
        let Some(sequence) = sequence(value) else {
            continue;
        };
        let event = serde_json::json!({
            "mark": "receive", "time": time,
            "last": row.key, "sequence": sequence
        });
        events.push(event);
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
