use serde_json::Value;
use std::path::Path;

pub fn strip_jsonc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut in_string = false;
    let mut escape = false;
    while let Some(ch) = chars.next() {
        if in_string {
            out.push(ch);
            if escape {
                escape = false;
            } else if ch == '\\' {
                escape = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        if ch == '"' {
            in_string = true;
            out.push(ch);
            continue;
        }
        if ch == '/' {
            match chars.peek() {
                Some('/') => {
                    chars.next();
                    for next in chars.by_ref() {
                        if next == '\n' {
                            out.push('\n');
                            break;
                        }
                    }
                    continue;
                }
                Some('*') => {
                    chars.next();
                    let mut prev = '\0';
                    for next in chars.by_ref() {
                        if prev == '*' && next == '/' {
                            break;
                        }
                        prev = next;
                    }
                    continue;
                }
                _ => {}
            }
        }
        out.push(ch);
    }
    out
}

pub fn parse_jsonish(text: &str) -> Result<Value, String> {
    let trimmed = text.trim_start_matches('\u{feff}');
    serde_json::from_str(trimmed)
        .or_else(|_| serde_json::from_str(&strip_jsonc(trimmed)))
        .map_err(|e| e.to_string())
}

pub fn parse_toml(text: &str) -> Result<toml::Value, String> {
    text.parse::<toml::Value>().map_err(|e| e.to_string())
}

pub fn parse_yaml(text: &str) -> Result<serde_yaml::Value, String> {
    serde_yaml::from_str(text).map_err(|e| e.to_string())
}

pub fn parse_file(path: &Path, text: &str) -> Result<String, String> {
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if name.ends_with(".toml") {
        parse_toml(text).map(|_| "toml".to_string())
    } else if name.ends_with(".yaml") || name.ends_with(".yml") {
        parse_yaml(text).map(|_| "yaml".to_string())
    } else {
        parse_jsonish(text).map(|_| "json".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jsonc_and_bom_parse() {
        let text = "\u{feff}{\n  // comment\n  \"mcpServers\": {\"a\": {\"command\": \"x\"}}\n}\n";
        let value = parse_jsonish(text).expect("jsonc");
        assert!(value.get("mcpServers").is_some());
    }

    #[test]
    fn reports_corrupt_toml() {
        assert!(parse_toml("[[[not toml").is_err());
    }
}
