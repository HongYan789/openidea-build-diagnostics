use openidea_plugin::{Diagnostic, Position, Range, Severity};
use std::collections::{BTreeMap, HashSet};

/// Strips ANSI escape sequences (e.g. `\x1b[31m`).
pub fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if matches!(chars.peek(), Some('[')) {
                chars.next();
                for next in chars.by_ref() {
                    if next.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Parses combined stdout/stderr from Gradle (`javac`), Maven (`maven-compiler-plugin`),
/// or generic compiler tools into per-file OpenIDEA diagnostics.
pub fn parse_build_output(
    raw_output: &str,
    project_dir: &str,
    include_warnings: bool,
) -> BTreeMap<String, Vec<Diagnostic>> {
    let clean = strip_ansi(raw_output);
    let lines: Vec<&str> = clean.lines().collect();
    let mut grouped: BTreeMap<String, Vec<Diagnostic>> = BTreeMap::new();
    let mut seen: HashSet<(String, u32, u32, String)> = HashSet::new();

    let mut i = 0;
    while i < lines.len() {
        let line = lines[i];

        // 1) Try Maven format: `[ERROR] /path/File.java:[202,54] message`
        if let Some((path, line_num, col_opt, severity, msg)) = parse_maven_header(line) {
            let mut details = vec![msg];
            let mut j = i + 1;
            while j < lines.len() {
                if let Some(detail) = parse_maven_continuation(lines[j]) {
                    details.push(detail);
                    j += 1;
                } else {
                    break;
                }
            }
            i = j;

            if severity == Severity::Warning && !include_warnings {
                continue;
            }

            let abs_path = resolve_path(&path, project_dir);
            let line_zero = line_num.saturating_sub(1);
            let start_col = col_opt.unwrap_or(1).saturating_sub(1);
            let end_col = start_col.saturating_add(1);
            let full_msg = details.join("\n");

            if seen.insert((abs_path.clone(), line_zero, start_col, full_msg.clone())) {
                let diag = make_diagnostic(line_zero, start_col, end_col, severity, full_msg, "maven");
                grouped.entry(abs_path).or_default().push(diag);
            }
            continue;
        }

        // 2) Try standard javac / Gradle / generic format:
        //    `/path/File.java:202: 错误: 找不到符号`
        //    `/path/File.java:202: error: cannot find symbol`
        //    `/path/File.java:202:54: error: ...`
        if let Some((path, line_num, col_opt, severity, msg)) = parse_javac_header(line) {
            let mut details = vec![msg];
            let mut source_line: Option<&str> = None;
            let mut caret_col: Option<u32> = None;
            let mut j = i + 1;

            // Optional source snippet line + caret (`^`) line
            if j + 1 < lines.len() && is_caret_line(lines[j + 1]) && !looks_like_header(lines[j]) {
                source_line = Some(lines[j]);
                caret_col = Some(caret_utf16_column(lines[j], lines[j + 1]));
                j += 2;
            } else if j < lines.len() && is_caret_line(lines[j]) {
                caret_col = Some(caret_char_offset(lines[j]));
                j += 1;
            }

            // Optional indented detail lines: `  符号: ...`, `  位置: ...`, `  symbol: ...`, etc.
            while j < lines.len() {
                if let Some(detail) = parse_javac_detail_line(lines[j]) {
                    details.push(detail);
                    j += 1;
                } else {
                    break;
                }
            }
            i = j;

            if severity == Severity::Warning && !include_warnings {
                continue;
            }

            let abs_path = resolve_path(&path, project_dir);
            let line_zero = line_num.saturating_sub(1);
            let start_col = caret_col.unwrap_or_else(|| col_opt.unwrap_or(1).saturating_sub(1));
            let end_col = compute_token_end_col(source_line, start_col);
            let full_msg = details.join("\n");

            if seen.insert((abs_path.clone(), line_zero, start_col, full_msg.clone())) {
                let diag = make_diagnostic(line_zero, start_col, end_col, severity, full_msg, "javac");
                grouped.entry(abs_path).or_default().push(diag);
            }
            continue;
        }

        i += 1;
    }

    grouped
}

fn make_diagnostic(
    line: u32,
    start_col: u32,
    end_col: u32,
    severity: Severity,
    message: String,
    source: &str,
) -> Diagnostic {
    Diagnostic {
        range: Range {
            start: Position { line, character: start_col },
            end: Position { line, character: end_col.max(start_col.saturating_add(1)) },
        },
        severity,
        message,
        code: None,
        source: Some(source.to_owned()),
        unnecessary: false,
        deprecated: false,
        related: Vec::new(),
    }
}

fn looks_like_header(line: &str) -> bool {
    parse_javac_header(line).is_some() || parse_maven_header(line).is_some()
}

/// Parses `[ERROR] /path/File.java:[202,54] message` or `[WARNING] ...`.
fn parse_maven_header(line: &str) -> Option<(String, u32, Option<u32>, Severity, String)> {
    let trimmed = line.trim_start();
    let (severity, rest) = if let Some(r) = trimmed.strip_prefix("[ERROR]") {
        (Severity::Error, r.trim_start())
    } else if let Some(r) = trimmed.strip_prefix("[WARNING]") {
        (Severity::Warning, r.trim_start())
    } else {
        return None;
    };

    let bracket_start = rest.find(":[")?;
    let path = rest[..bracket_start].trim();
    if !is_source_file_path(path) {
        return None;
    }

    let after = &rest[bracket_start + 2..];
    let bracket_end = after.find(']')?;
    let coords = &after[..bracket_end];
    let msg = after[bracket_end + 1..].trim();
    if msg.is_empty() {
        return None;
    }

    let mut parts = coords.split(',');
    let line_num: u32 = parts.next()?.trim().parse().ok()?;
    let col_num: Option<u32> = parts.next().and_then(|s| s.trim().parse().ok());

    Some((path.to_owned(), line_num, col_num, severity, msg.to_owned()))
}

fn parse_maven_continuation(line: &str) -> Option<String> {
    let trimmed = line.trim_start();
    let rest = trimmed
        .strip_prefix("[ERROR]")
        .or_else(|| trimmed.strip_prefix("[WARNING]"))?;
    // Continuation lines in maven-compiler-plugin are indented with >= 2 spaces after `[ERROR]`.
    if !rest.starts_with("  ") {
        return None;
    }
    let content = rest.trim();
    if content.is_empty() || parse_maven_header(line).is_some() {
        return None;
    }
    if is_detail_prefix(content) {
        Some(content.to_owned())
    } else {
        None
    }
}

/// Parses `/path/File.java:202: 错误: 找不到符号` or `/path/File.java:202:54: error: ...`.
fn parse_javac_header(line: &str) -> Option<(String, u32, Option<u32>, Severity, String)> {
    let trimmed = line.trim_end();
    // Strip optional Gradle/Maven prefix like `e: ` or `w: ` (Kotlin) is handled separately if needed;
    // here we look for `.java:` or `.kt:` or `.groovy:` or `.scala:`.
    let ext_idx = find_source_ext_colon(trimmed)?;
    let path = trimmed[..ext_idx].trim();
    if path.is_empty() || path.contains(' ') && !path.starts_with('/') && !looks_windows_abs(path) {
        // Allow spaces in absolute paths, reject random prose sentences.
        return None;
    }

    let rest = &trimmed[ext_idx + 1..];
    // Parse `<line>:` and optional `<col>:`
    let first_colon = rest.find(':')?;
    let line_num: u32 = rest[..first_colon].trim().parse().ok()?;
    let after_line = &rest[first_colon + 1..];

    let (col_opt, after_coords) = if let Some(second_colon) = after_line.find(':') {
        if let Ok(col) = after_line[..second_colon].trim().parse::<u32>() {
            (Some(col), &after_line[second_colon + 1..])
        } else {
            (None, after_line)
        }
    } else {
        (None, after_line)
    };

    let after_coords = after_coords.trim_start();
    let (severity, msg) = if let Some(m) = after_coords.strip_prefix("错误:") {
        (Severity::Error, m.trim())
    } else if let Some(m) = after_coords.strip_prefix("error:") {
        (Severity::Error, m.trim())
    } else if let Some(m) = after_coords.strip_prefix("警告:") {
        (Severity::Warning, m.trim())
    } else if let Some(m) = after_coords.strip_prefix("warning:") {
        (Severity::Warning, m.trim())
    } else {
        return None;
    };

    if msg.is_empty() {
        return None;
    }

    Some((path.to_owned(), line_num, col_opt, severity, msg.to_owned()))
}

fn find_source_ext_colon(s: &str) -> Option<usize> {
    for ext in [".java:", ".kt:", ".kts:", ".groovy:", ".scala:"] {
        if let Some(pos) = s.find(ext) {
            return Some(pos + ext.len() - 1);
        }
    }
    None
}

fn is_source_file_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.ends_with(".java")
        || lower.ends_with(".kt")
        || lower.ends_with(".kts")
        || lower.ends_with(".groovy")
        || lower.ends_with(".scala")
}

fn looks_windows_abs(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && (bytes[2] == b'\\' || bytes[2] == b'/')
}

fn is_caret_line(line: &str) -> bool {
    let trimmed = line.trim();
    trimmed == "^"
}

fn caret_char_offset(caret_line: &str) -> u32 {
    caret_line
        .chars()
        .take_while(|&c| c != '^')
        .count() as u32
}

/// Converts the visual column of `^` on `caret_line` into a UTF-16 code unit offset on `source_line`.
fn caret_utf16_column(source_line: &str, caret_line: &str) -> u32 {
    let target_chars = caret_char_offset(caret_line) as usize;
    let mut utf16 = 0u32;
    for (idx, ch) in source_line.chars().enumerate() {
        if idx >= target_chars {
            break;
        }
        utf16 += ch.len_utf16() as u32;
    }
    utf16
}

/// Extends the highlight range from `start_col` across the token/member call on `source_line`
/// so the squiggle covers e.g. `.getCompanyId` instead of a single dot.
fn compute_token_end_col(source_line: Option<&str>, start_col: u32) -> u32 {
    let Some(line) = source_line else {
        return start_col.saturating_add(1);
    };

    // Walk to the char corresponding to `start_col` (in UTF-16 units).
    let mut utf16 = 0u32;
    let mut byte_start = None;
    for (byte_idx, ch) in line.char_indices() {
        if utf16 >= start_col {
            byte_start = Some(byte_idx);
            break;
        }
        utf16 += ch.len_utf16() as u32;
    }
    let Some(byte_start) = byte_start else {
        return start_col.saturating_add(1);
    };

    let tail = &line[byte_start..];
    let mut chars = tail.chars().peekable();
    let mut width_utf16 = 0u32;

    // If caret points at `.` (e.g., `dto.getCompanyId()`), include the `.` and the following identifier.
    if matches!(chars.peek(), Some('.')) {
        chars.next();
        width_utf16 += 1;
    }

    while let Some(&ch) = chars.peek() {
        if ch.is_alphanumeric() || ch == '_' || ch == '$' {
            width_utf16 += ch.len_utf16() as u32;
            chars.next();
        } else {
            break;
        }
    }

    if width_utf16 == 0 {
        start_col.saturating_add(1)
    } else {
        start_col.saturating_add(width_utf16)
    }
}

fn parse_javac_detail_line(line: &str) -> Option<String> {
    if !line.starts_with("  ") && !line.starts_with('\t') {
        return None;
    }
    let content = line.trim();
    if content.is_empty() || is_caret_line(content) || looks_like_header(content) {
        return None;
    }
    if is_detail_prefix(content) {
        Some(content.to_owned())
    } else {
        None
    }
}

fn is_detail_prefix(content: &str) -> bool {
    const PREFIXES: &[&str] = &[
        "符号:",
        "位置:",
        "原因:",
        "需要:",
        "找到:",
        "symbol:",
        "location:",
        "reason:",
        "required:",
        "found:",
        "where:",
        "其中:",
    ];
    PREFIXES.iter().any(|p| content.starts_with(p))
}

fn resolve_path(path: &str, project_dir: &str) -> String {
    if path.starts_with('/') || looks_windows_abs(path) {
        path.to_owned()
    } else {
        let base = project_dir.trim_end_matches('/');
        let rel = path.trim_start_matches("./");
        format!("{base}/{rel}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_chinese_gradle_javac_output() {
        let sample = r#"
> Task :jzt-user-server:compileJava FAILED
/Users/hongyan/work/jzt/code/yjj/jzt-user-cc/jzt-user-server/src/main/java/com/jzt/zhcai/user/companyinfo/service/impl/CompanyBusinessManagerServiceImpl.java:202: 错误: 找不到符号
        if (Objects.isNull(dto) || Objects.isNull(dto.getCompanyId())) {
                                                     ^
  符号:   方法 getCompanyId()
  位置: 类型为DeleteBusinessManagerDTO的变量 dto
/Users/hongyan/work/jzt/code/yjj/jzt-user-cc/jzt-user-server/src/main/java/com/jzt/zhcai/user/companyinfo/service/impl/CompanyBusinessManagerServiceImpl.java:205: 错误: 找不到符号
        UserCompanyBusinessManagerDO existing = businessManagerMapper.selectActiveByCompanyId(dto.getCompanyId());
                                                                                                 ^
  符号:   方法 getCompanyId()
  位置: 类型为DeleteBusinessManagerDTO的变量 dto
/Users/hongyan/work/jzt/code/yjj/jzt-user-cc/jzt-user-server/src/main/java/com/jzt/zhcai/user/companyinfo/service/impl/CompanyBusinessManagerServiceImpl.java:211: 错误: 找不到符号
            log.warn("单条删除业务经理被拦截：企业{}已存在灯塔来源记录", dto.getCompanyId());
                                                     ^
  符号:   方法 getCompanyId()
  位置: 类型为DeleteBusinessManagerDTO的变量 dto
3 个错误
"#;

        let map = parse_build_output(sample, "/Users/hongyan/work/jzt/code/yjj/jzt-user-cc", false);
        assert_eq!(map.len(), 1);
        let file = "/Users/hongyan/work/jzt/code/yjj/jzt-user-cc/jzt-user-server/src/main/java/com/jzt/zhcai/user/companyinfo/service/impl/CompanyBusinessManagerServiceImpl.java";
        let diags = map.get(file).expect("diagnostics for file");
        assert_eq!(diags.len(), 3);

        assert_eq!(diags[0].range.start.line, 201);
        assert_eq!(diags[0].range.start.character, 53);
        assert_eq!(diags[0].range.end.character, 53 + ".getCompanyId".len() as u32);
        assert_eq!(diags[0].severity, Severity::Error);
        assert!(diags[0].message.contains("找不到符号"));
        assert!(diags[0].message.contains("方法 getCompanyId()"));
        assert!(diags[0].message.contains("DeleteBusinessManagerDTO"));

        assert_eq!(diags[1].range.start.line, 204);
        assert_eq!(diags[2].range.start.line, 210);
    }

    #[test]
    fn parses_english_javac_and_filters_warnings() {
        let sample = r#"
/repo/src/Main.java:10: warning: [deprecation] oldMethod() in Foo has been deprecated
        foo.oldMethod();
           ^
/repo/src/Main.java:14: error: incompatible types: String cannot be converted to int
        int x = "hello";
                ^
"#;
        let without_warn = parse_build_output(sample, "/repo", false);
        assert_eq!(without_warn["/repo/src/Main.java"].len(), 1);
        assert_eq!(without_warn["/repo/src/Main.java"][0].range.start.line, 13);

        let with_warn = parse_build_output(sample, "/repo", true);
        assert_eq!(with_warn["/repo/src/Main.java"].len(), 2);
        assert_eq!(with_warn["/repo/src/Main.java"][0].severity, Severity::Warning);
    }

    #[test]
    fn parses_maven_compiler_errors_with_ansi() {
        let sample = "\x1b[1;31m[ERROR]\x1b[m /repo/svc-a/src/main/java/App.java:[42,27] 找不到符号\n\
[ERROR]   符号:   方法 getCompanyId()\n\
[ERROR]   位置: 类型为OrderDTO的变量 order\n\
[WARNING] /repo/svc-a/src/main/java/App.java:[10,5] deprecated API\n";

        let map = parse_build_output(sample, "/repo", false);
        let diags = &map["/repo/svc-a/src/main/java/App.java"];
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].range.start.line, 41);
        assert_eq!(diags[0].range.start.character, 26);
        assert!(diags[0].message.contains("方法 getCompanyId()"));
        assert!(diags[0].message.contains("OrderDTO"));
    }
}
