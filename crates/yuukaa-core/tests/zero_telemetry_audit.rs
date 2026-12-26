use std::fs;
use std::path::Path;

use yuukaa_core::privacy::audit_source_for_trackers;

fn scan_dir(dir: &Path, failures: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            scan_dir(&path, failures);
            continue;
        }
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if !matches!(ext, "html" | "css" | "js" | "kt" | "rs") {
            continue;
        }
        if path.file_name().and_then(|n| n.to_str()) == Some("privacy.rs") {
            // Contains the blocklist signatures themselves.
            continue;
        }
        let Ok(content) = fs::read_to_string(&path) else {
            continue;
        };
        for finding in audit_source_for_trackers(&content) {
            failures.push(format!(
                "{}:{} matched forbidden tracker/CDN signature `{}`",
                path.display(),
                finding.line,
                finding.signature
            ));
        }
    }
}

#[test]
fn zero_telemetry_and_zero_cdn_audit_on_ui_and_crates() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut failures = Vec::new();
    scan_dir(&root.join("assets/ui"), &mut failures);
    scan_dir(&root.join("crates"), &mut failures);
    assert!(
        failures.is_empty(),
        "Zero-telemetry audit failed:\n{}",
        failures.join("\n")
    );
}
