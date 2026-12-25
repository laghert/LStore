//! Postęp operacji na Dynamic Island CrystalDE (JSONL na `crystalde.sock`).

use std::io::Write;
use std::os::unix::net::UnixStream;
use std::time::Duration;

pub enum State<'a> {
    Running { fraction: f64, status: &'a str },
    Finished(Result<(), &'a str>),
}

pub fn line(job: u64, title: &str, state: State) -> String {
    let id = format!("lstore-{job}");
    match state {
        State::Running { fraction, status } => serde_json::json!({
            "op": "progress",
            "id": id,
            "title": title,
            "subtitle": status,
            "fraction": fraction.clamp(0.0, 1.0),
            "icon": "system-software-install-symbolic",
        }),
        State::Finished(result) => serde_json::json!({
            "op": "progress_done",
            "id": id,
            "title": title,
            "subtitle": result.err().unwrap_or("Gotowe"),
        }),
    }
    .to_string()
}

pub fn send(line: &str) {
    let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") else { return };
    if let Ok(mut stream) = UnixStream::connect(std::path::Path::new(&dir).join("crystalde.sock")) {
        let _ = stream.set_write_timeout(Some(Duration::from_millis(50)));
        let _ = writeln!(stream, "{line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_progress_and_result() {
        let v: serde_json::Value = serde_json::from_str(&line(3, "Blender", State::Running { fraction: 1.4, status: "x" })).unwrap();
        assert_eq!((v["op"].as_str(), v["fraction"].as_f64()), (Some("progress"), Some(1.0)));
        let v: serde_json::Value = serde_json::from_str(&line(3, "Blender", State::Finished(Err("brak sieci")))).unwrap();
        assert_eq!(v["subtitle"], "brak sieci");
    }
}
