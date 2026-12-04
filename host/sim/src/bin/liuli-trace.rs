//! Extract and validate one complete boot's `LIULI_TRACE` stream into a `.trace` file.

use liuli::core::trace::{CoreTraceOp, TraceMeta, parse_meta_comment, parse_trace_record};
use std::env;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn extract_trace<R: Read>(reader: R) -> Result<(String, u64, u64), String> {
    let mut reader = BufReader::new(reader);
    let mut line_buf = Vec::new();
    let mut out = String::new();
    let mut expected: u64 = 0;
    let mut last_ms: u64 = 0;
    let mut contacts: u64 = 0;
    let mut meta = TraceMeta::default();

    loop {
        line_buf.clear();
        let n = reader
            .read_until(b'\n', &mut line_buf)
            .map_err(|e| format!("read trace input: {e}"))?;
        if n == 0 {
            break;
        }
        if !line_buf.starts_with(b"LIULI_TRACE ") {
            continue;
        }
        if !line_buf.ends_with(b"\n") {
            return Err("truncated trace record".into());
        }
        while matches!(line_buf.last(), Some(b'\n' | b'\r')) {
            line_buf.pop();
        }
        let line = std::str::from_utf8(&line_buf).map_err(|_| "non-UTF-8 trace record")?;
        if !line.is_ascii() {
            return Err("non-ASCII trace record".into());
        }
        let mut parts = line.splitn(3, ' ');
        let _prefix = parts.next();
        let seq_str = parts
            .next()
            .ok_or_else(|| "malformed LIULI_TRACE record".to_string())?;
        let body = parts
            .next()
            .ok_or_else(|| "malformed LIULI_TRACE record".to_string())?;
        let seq: u64 = seq_str
            .parse()
            .map_err(|_| format!("invalid sequence number: {seq_str}"))?;
        if seq != expected {
            return Err(format!(
                "missing record or new boot: expected {expected}, got {seq_str}"
            ));
        }
        if expected == 0 {
            if body != "liuli-trace 1" {
                return Err("missing boot header; start capture before reset".into());
            }
        } else if !parse_meta_comment(body, &mut meta)
            .map_err(|e| format!("invalid trace record at {seq}: {e}: {body}"))?
        {
            let (ts, op) = parse_trace_record(body)
                .map_err(|e| format!("invalid trace record at {seq}: {e}: {body}"))?;
            if ts.0 < last_ms {
                return Err(format!("invalid timestamp at {seq}"));
            }
            last_ms = ts.0;
            if !matches!(op, CoreTraceOp::Tick) {
                contacts += 1;
            }
        }
        out.push_str(body);
        out.push('\n');
        expected += 1;
    }

    if contacts == 0 {
        return Err("no input events; capture from boot and interact with the screen".into());
    }
    Ok((out, expected - 1, contacts))
}

fn write_atomic(path: &Path, contents: &str) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let tmp = parent.join(format!(".liuli-trace-{}.tmp", std::process::id()));
    let write_res = (|| -> io::Result<()> {
        let file = File::create(&tmp)?;
        let mut writer = BufWriter::new(file);
        writer.write_all(contents.as_bytes())?;
        writer.flush()?;
        Ok(())
    })();
    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }
    if let Err(err) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(err);
    }
    Ok(())
}

fn run() -> Result<(), String> {
    let mut input: Option<PathBuf> = None;
    let mut output: Option<PathBuf> = None;
    let mut args = env::args_os().skip(1);
    while let Some(arg) = args.next() {
        let s = arg.to_string_lossy();
        match s.as_ref() {
            "--in" | "--log" => {
                input = Some(PathBuf::from(
                    args.next()
                        .ok_or_else(|| format!("missing path after {s}"))?,
                ));
            }
            "--out" => {
                output = Some(PathBuf::from(
                    args.next()
                        .ok_or_else(|| "missing path after --out".to_string())?,
                ));
            }
            "-h" | "--help" => {
                println!("Usage: liuli-trace [--in <serial.log>] [--out <trace.out>]");
                return Ok(());
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }

    let (rendered, records, contacts) = match input {
        Some(path) => {
            let file = File::open(&path).map_err(|e| format!("open {}: {e}", path.display()))?;
            extract_trace(file)?
        }
        None => extract_trace(io::stdin().lock())?,
    };

    match output {
        Some(path) => {
            write_atomic(&path, &rendered).map_err(|e| format!("write {}: {e}", path.display()))?;
            println!(
                "{records} records, {contacts} pointer events -> {}",
                path.display()
            );
        }
        None => {
            io::stdout()
                .write_all(rendered.as_bytes())
                .map_err(|e| format!("write stdout: {e}"))?;
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("{err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_valid_boot_stream_and_counts_contacts() {
        let raw = b"boot log...\nLIULI_TRACE 0 liuli-trace 1\r\r\nLIULI_TRACE 1 # meta size=240x536\nLIULI_TRACE 2 10 tick\nLIULI_TRACE 3 25 kind=down&v=0&x=12&y=34\nLIULI_TRACE 4 50 kind=up&v=0&x=12&y=34\n";
        let (out, records, contacts) = extract_trace(&raw[..]).unwrap();
        assert_eq!(records, 4);
        assert_eq!(contacts, 2);
        assert_eq!(
            out,
            "liuli-trace 1\n# meta size=240x536\n10 tick\n25 kind=down&v=0&x=12&y=34\n50 kind=up&v=0&x=12&y=34\n"
        );
    }

    #[test]
    fn rejects_missing_header_backwards_time_and_no_events() {
        assert!(extract_trace(&b"LIULI_TRACE 0 10 tick\n"[..]).is_err());
        assert!(
            extract_trace(&b"LIULI_TRACE 0 liuli-trace 1\nLIULI_TRACE 1 50 kind=activate\nLIULI_TRACE 2 40 kind=back\n"[..])
                .is_err()
        );
        assert!(
            extract_trace(&b"LIULI_TRACE 0 liuli-trace 1\nLIULI_TRACE 1 10 tick\n"[..]).is_err()
        );
        assert!(
            extract_trace(&b"LIULI_TRACE 0 liuli-trace 1\nLIULI_TRACE 1 10 kind=activate"[..])
                .is_err()
        );
    }
}
