use std::collections::HashMap;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;
use walkdir::WalkDir;

use crate::models::IfcFileInfo;

// ── Compiled regexes (compiled once, reused for every file) ─────────────────

static RE_FILE_DESC: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)FILE_DESCRIPTION\s*\(\s*\(\s*'([^']*)'").unwrap()
});

static RE_FILE_SCHEMA: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)FILE_SCHEMA\s*\(\s*\(\s*'([^']+)'").unwrap()
});

static RE_FILE_NAME: LazyLock<Regex> = LazyLock::new(|| {
    // Capture everything between FILE_NAME( and the closing );
    // We handle the case where the record spans multiple lines by using [\s\S]
    Regex::new(r"(?i)FILE_NAME\s*\(([\s\S]*?)\)\s*;").unwrap()
});

static RE_ORG: LazyLock<Regex> = LazyLock::new(|| {
    // #N= IFCORGANIZATION($,'Name',...)  – Name is 2nd parameter
    Regex::new(r"(?i)#(\d+)\s*=\s*IFCORGANIZATION\s*\([^,]*,\s*'([^']*)'").unwrap()
});

static RE_APP: LazyLock<Regex> = LazyLock::new(|| {
    // #N= IFCAPPLICATION(#OrgRef,'Version','FullName','Identifier')
    Regex::new(
        r"(?i)#\d+\s*=\s*IFCAPPLICATION\s*\(\s*#(\d+)\s*,\s*'([^']*)'\s*,\s*'([^']*)'\s*,\s*'([^']*)'\s*\)"
    ).unwrap()
});

// ── Public API ───────────────────────────────────────────────────────────────

/// Recursively scan `folder` for `.ifc` files and parse each one.
pub fn scan_folder(folder: &Path) -> Vec<IfcFileInfo> {
    WalkDir::new(folder)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| {
            e.file_type().is_file()
                && e.path()
                    .extension()
                    .map(|x| x.eq_ignore_ascii_case("ifc"))
                    .unwrap_or(false)
        })
        .map(|e| {
            let abs = e.path().to_path_buf();
            let rel = abs
                .strip_prefix(folder)
                .unwrap_or(&abs)
                .to_string_lossy()
                .into_owned();
            let mut info = parse_ifc_file(&abs);
            info.relative_path = rel;
            info
        })
        .collect()
}

/// Parse a single IFC (STEP physical file) and extract metadata.
pub fn parse_ifc_file(path: &Path) -> IfcFileInfo {
    let file_name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let file_path = path.to_string_lossy().into_owned();

    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) => {
            return IfcFileInfo {
                file_name,
                file_path,
                error: Some(format!("Read error: {e}")),
                ..Default::default()
            }
        }
    };

    let content = String::from_utf8_lossy(&bytes).into_owned();

    let mut info = IfcFileInfo {
        file_name,
        file_path,
        ..Default::default()
    };

    // ── STEP HEADER section ──────────────────────────────────────────────────
    let header_end = content
        .to_uppercase()
        .find("DATA;")
        .unwrap_or(content.len().min(8192));
    let header = &content[..header_end];

    info.view_definition = extract_file_description(header);
    info.ifc_version = extract_file_schema(header);
    info.originating_system = extract_originating_system(header);

    // ── DATA section ────────────────────────────────────────────────────────
    let data_start = content.to_uppercase().find("DATA;").unwrap_or(content.len());
    // Only scan the first ~60 KB of DATA; IFCAPPLICATION is always near the top
    let scan_end = (data_start + 65536).min(content.len());
    let data_head = &content[data_start..scan_end];

    let (app_full, app_dev, app_ver, app_id) = extract_application(data_head);
    info.application_full_name = app_full;
    info.application_developer = app_dev;
    info.application_version = app_ver;
    info.application_identifier = app_id;

    // Georeference: scan the full DATA section (entity names are uppercase)
    let data_all = &content[data_start..];
    info.has_georeference =
        data_all.contains("IFCMAPCONVERSION") || data_all.contains("IFCPROJECTEDCRS");

    info
}

// ── Header parsers ───────────────────────────────────────────────────────────

fn extract_file_description(header: &str) -> String {
    RE_FILE_DESC
        .captures(header)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().trim().to_string())
        .unwrap_or_default()
}

fn extract_file_schema(header: &str) -> String {
    RE_FILE_SCHEMA
        .captures(header)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().trim().to_string())
        .unwrap_or_default()
}

fn extract_originating_system(header: &str) -> String {
    // FILE_NAME('name','time',('authors'),('orgs'),'preprocessor','originating_system','auth')
    // Originating system is the 6th parameter (index 5, 0-based)
    if let Some(caps) = RE_FILE_NAME.captures(header) {
        let args = caps.get(1).map(|m| m.as_str()).unwrap_or("");
        let parts = split_step_args(args);
        if parts.len() >= 6 {
            return strip_quotes(&parts[5]).to_string();
        }
    }
    String::new()
}

// ── DATA section parsers ─────────────────────────────────────────────────────

fn extract_application(data: &str) -> (String, String, String, String) {
    // Build org_id → org_name map
    let mut org_map: HashMap<u32, String> = HashMap::new();
    for caps in RE_ORG.captures_iter(data) {
        let id: u32 = caps[1].parse().unwrap_or(0);
        org_map.insert(id, caps[2].to_string());
    }

    // Find IFCAPPLICATION
    if let Some(caps) = RE_APP.captures(data) {
        let org_id: u32 = caps[1].parse().unwrap_or(0);
        let version = caps[2].to_string();
        let full_name = caps[3].to_string();
        let identifier = caps[4].to_string();
        let developer = org_map.get(&org_id).cloned().unwrap_or_default();
        return (full_name, developer, version, identifier);
    }

    (String::new(), String::new(), String::new(), String::new())
}

// ── STEP argument helpers ─────────────────────────────────────────────────────

/// Split a STEP argument list by top-level commas, respecting quote and paren nesting.
fn split_step_args(args: &str) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    let mut depth = 0i32;
    let mut in_quote = false;
    let mut current = String::new();
    let chars: Vec<char> = args.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let c = chars[i];
        if in_quote {
            current.push(c);
            if c == '\'' {
                // '' is an escaped single quote in STEP
                if i + 1 < chars.len() && chars[i + 1] == '\'' {
                    current.push('\'');
                    i += 1;
                } else {
                    in_quote = false;
                }
            }
        } else {
            match c {
                '\'' => {
                    in_quote = true;
                    current.push(c);
                }
                '(' => {
                    depth += 1;
                    current.push(c);
                }
                ')' => {
                    depth -= 1;
                    current.push(c);
                }
                ',' if depth == 0 => {
                    parts.push(current.trim().to_string());
                    current = String::new();
                }
                _ => {
                    current.push(c);
                }
            }
        }
        i += 1;
    }

    let tail = current.trim().to_string();
    if !tail.is_empty() {
        parts.push(tail);
    }
    parts
}

fn strip_quotes(s: &str) -> &str {
    let s = s.trim();
    if s.len() >= 2 && s.starts_with('\'') && s.ends_with('\'') {
        &s[1..s.len() - 1]
    } else {
        s
    }
}
