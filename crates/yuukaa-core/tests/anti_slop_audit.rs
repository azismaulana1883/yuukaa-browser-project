use std::fs;
use std::path::Path;

use yuukaa_core::shims;

/// Regression test for the proven `http://yuukaa.localhost/home.html:92` crash:
/// `Uncaught TypeError: Cannot read properties of null (reading 'appendChild')`.
#[test]
fn cosmetic_js_guards_null_dom_and_skips_internal_pages() {
    let js = shims::COSMETIC_JS;
    assert!(
        js.contains("startsWith('yuukaa.')") && js.contains("location.protocol === 'yuukaa:'"),
        "COSMETIC_JS must skip internal yuukaa:// pages"
    );
    assert!(
        js.contains("if (!root || typeof root.appendChild !== 'function') return false;"),
        "COSMETIC_JS must guard against null document.head and documentElement"
    );
    assert!(
        js.contains("DOMContentLoaded") && js.contains("MutationObserver"),
        "COSMETIC_JS must defer mounting when injected at document_creation"
    );
    assert!(
        shims::PRIVACY_SHIELD_JS.contains("startsWith('yuukaa.')"),
        "PRIVACY_SHIELD_JS must skip internal yuukaa:// pages"
    );
}

/// Automated Hallmark-inspired anti-AI-slop gate across all desktop UI assets and Android Theme.
#[test]
fn ui_passes_anti_ai_slop_hallmark_gates() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let banned = [
        ".aura-orb",
        "orbFloat",
        "filter: blur(80px)",
        "backdrop-filter: blur(",
        "#9669ff",
        "#8b5cf6",
        "#7c4dff",
        "#f472b6",
        "aurora_violet",
        "sakura_dusk",
        "Aura Dinamis",
        "Shield Pulse",
        "Engine Pulse",
        "Control Center",
        "-webkit-background-clip: text",
        "background-clip: text",
        "M2 36 C 28 32", // static fake sparkline in old home.html
    ];

    let files = [
        root.join("assets/ui/tokens.css"),
        root.join("assets/ui/shell.html"),
        root.join("assets/ui/home.html"),
        root.join("assets/ui/settings.html"),
        root.join("assets/ui/pages.html"),
        root.join("assets/ui/suggest.html"),
        root.join("android/app/src/main/java/com/yuukaa/browser/ui/Theme.kt"),
        root.join("android/app/src/main/java/com/yuukaa/browser/ui/BrowserScreen.kt"),
    ];

    let mut violations = Vec::new();
    for path in &files {
        let content = fs::read_to_string(path)
            .unwrap_or_else(|e| panic!("missing {}: {e}", path.display()));
        let lower = content.to_ascii_lowercase();
        for pat in banned {
            if lower.contains(&pat.to_ascii_lowercase()) {
                violations.push(format!("{} contains banned AI-slop pattern `{pat}`", path.display()));
            }
        }
    }

    // Strict heydamir/unslop gates: no 700-900 font weights in desktop CSS/HTML, no Chrome clone hexes.
    let desktop_ui_files = [
        root.join("assets/ui/tokens.css"),
        root.join("assets/ui/shell.html"),
        root.join("assets/ui/home.html"),
        root.join("assets/ui/settings.html"),
        root.join("assets/ui/pages.html"),
        root.join("assets/ui/suggest.html"),
    ];
    for path in &desktop_ui_files {
        let content = fs::read_to_string(path).unwrap();
        let lower = content.to_ascii_lowercase();
        for pat in ["font-weight: 700", "font-weight:700", "font-weight: 800", "font-weight: 900", "font-weight:800", "font-weight:900"] {
            if lower.contains(pat) {
                violations.push(format!("{} violates unslop weight rule `{pat}`", path.display()));
            }
        }
    }

    // No Chrome-clone palette hexes in tokens.css or Android Theme.kt.
    for path in [
        root.join("assets/ui/tokens.css"),
        root.join("android/app/src/main/java/com/yuukaa/browser/ui/Theme.kt"),
    ] {
        let lower = fs::read_to_string(&path).unwrap().to_ascii_lowercase();
        for pat in ["#1a73e8", "#dee1e6", "#202124", "1a73e8", "dee1e6", "202124"] {
            if lower.contains(pat) {
                violations.push(format!("{} still contains Chrome-clone hex `{pat}`", path.display()));
            }
        }
    }

    // Strict Android unslop checks: no vertical gradients, neon Tailwind hexes, emojis, or hype copy.
    let browser_kt = fs::read_to_string(
        root.join("android/app/src/main/java/com/yuukaa/browser/ui/BrowserScreen.kt"),
    )
    .unwrap();
    for pat in [
        "verticalGradient",
        "0xFF10B981",
        "0xFFEF4444",
        "0xFF0A0B10",
        "0xFFFCA5A5",
        "0xFF34D399",
        "0xFFFCD34D",
        "0xFF7DD3FC",
        "FontWeight.Bold",
        "Zero-Tracker",
        "Zero Trace",
        "Quick Control",
        "🕵",
        "❯",
    ] {
        if browser_kt.contains(pat) {
            violations.push(format!("BrowserScreen.kt violates unslop rule `{pat}`"));
        }
    }

    // No emojis or checkmark symbols in desktop main.rs status pills/toasts.
    let main_rs = fs::read_to_string(root.join("crates/yuukaa-desktop/src/main.rs")).unwrap();
    for pat in ["🛡", "✦", "🌙", "✓"] {
        if main_rs.contains(pat) {
            violations.push(format!("main.rs still contains emoji/symbol `{pat}` in UI text"));
        }
    }

    // Ensure Light/Dark/System, Home Background Customize, Widgets, and Top Address Bar Suggest exist!
    let settings = fs::read_to_string(root.join("assets/ui/settings.html")).unwrap();
    assert!(settings.contains("data-val=\"system\""), "settings.html missing System theme option");

    let home = fs::read_to_string(root.join("assets/ui/home.html")).unwrap();
    assert!(home.contains("pick_bg"), "home.html missing direct custom background upload menu");
    assert!(home.contains("shortcutsGrid"), "home.html missing shortcuts widget");
    assert!(home.contains("scratchpad"), "home.html missing offline notes widget");

    let shell = fs::read_to_string(root.join("assets/ui/shell.html")).unwrap();
    assert!(shell.contains("suggest_query"), "shell.html missing top address bar live suggestions");
    assert!(shell.contains("omniSuggest"), "shell.html missing top address bar dropdown container");
    assert!(!shell.contains("overflow-x: auto"), "tab strip must shrink dynamically without scrollbar");
    assert!(shell.contains("sb-hover") && shell.contains("tab-fav"), "shell.html missing Chrome-style hover favicon sidebar");
    assert!(shell.contains("vendor/motion.min.js"), "shell.html must load local offline motion bundle");

    assert!(
        violations.is_empty(),
        "Anti-AI-slop gate failed:\n{}",
        violations.join("\n")
    );
}
