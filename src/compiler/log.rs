//! Extract readable diagnostics from a TeX `.log` file.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub file: Option<String>,
    pub line: Option<u32>,
    pub message: String,
    pub context: Vec<String>,
    pub hint: Option<String>,
}

/// Split `path/file.tex:12: message` (the `-file-line-error` format).
pub fn split_file_line_error(line: &str) -> Option<(&str, u32, &str)> {
    for (idx, _) in line.match_indices(':') {
        if idx == 0 {
            continue;
        }
        let rest = &line[idx + 1..];
        let digits = rest.chars().take_while(|c| c.is_ascii_digit()).count();
        if digits == 0 || !rest[digits..].starts_with(": ") {
            continue;
        }
        let file = &line[..idx];
        if file.starts_with('!') || !file.contains('.') {
            continue;
        }
        if let Ok(n) = rest[..digits].parse::<u32>() {
            return Some((file, n, &rest[digits + 2..]));
        }
    }
    None
}

fn is_noise(message: &str) -> bool {
    let m = message.trim();
    m.starts_with("==> Fatal error") || m.starts_with("Emergency stop") || m.is_empty()
}

pub fn parse_log(log: &str) -> Vec<Diagnostic> {
    let lines: Vec<&str> = log.lines().collect();
    let mut out: Vec<Diagnostic> = Vec::new();
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];

        if let Some((file, ln, msg)) = split_file_line_error(line) {
            let mut context = Vec::new();
            let mut j = i + 1;
            while j < lines.len() && context.len() < 2 && !lines[j].trim().is_empty() {
                context.push(lines[j].trim_end().to_string());
                j += 1;
            }
            if !is_noise(msg) {
                out.push(Diagnostic {
                    file: Some(file.trim_start_matches("./").to_string()),
                    line: Some(ln),
                    message: msg.trim().to_string(),
                    context,
                    hint: None,
                });
            }
            i = j.max(i + 1);
            continue;
        }

        if let Some(msg) = line.strip_prefix("! ") {
            let mut ln = None;
            let mut context = Vec::new();
            let end = (i + 10).min(lines.len());
            for j in (i + 1)..end {
                if let Some(rest) = lines[j].strip_prefix("l.") {
                    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
                    ln = digits.parse().ok();
                    context.push(lines[j].trim_end().to_string());
                    if let Some(next) = lines.get(j + 1) {
                        if !next.trim().is_empty() {
                            context.push(next.trim_end().to_string());
                        }
                    }
                    break;
                }
            }
            if !is_noise(msg) {
                out.push(Diagnostic {
                    file: None,
                    line: ln,
                    message: msg.trim().to_string(),
                    context,
                    hint: None,
                });
            }
        }
        i += 1;
    }

    out.dedup_by(|a, b| a.file == b.file && a.line == b.line && a.message == b.message);
    for d in &mut out {
        d.hint = hint_for(&d.message);
    }
    out
}

/// Number of LaTeX/package/class warnings in the log.
pub fn count_warnings(log: &str) -> usize {
    log.lines()
        .filter(|l| {
            l.contains("Warning:")
                && (l.starts_with("LaTeX Warning:")
                    || l.starts_with("Package ")
                    || l.starts_with("Class "))
        })
        .count()
}

fn hint_for(message: &str) -> Option<String> {
    let lower = message.to_lowercase();

    if lower.contains("not found") {
        if let Some(start) = message.find("File `") {
            let rest = &message[start + 6..];
            if let Some(end) = rest.find('\'') {
                let name = &rest[..end];
                let stem = name.rsplit_once('.').map(|(s, _)| s).unwrap_or(name);
                return Some(format!(
                    "Missing `{name}`. With TeX Live try `tlmgr install {stem}` (the package name can differ \
                     from the file name; may need sudo). On a distro install, add the matching texlive-* package."
                ));
            }
        }
    }
    if lower.contains("undefined control sequence") {
        return Some(
            "Check for a typo, or a missing \\usepackage{...} that defines this command.".into(),
        );
    }
    if lower.contains("unicode character") || lower.contains("inputenc error") {
        return Some(
            "pdfLaTeX has limited Unicode support. Try `--engine xelatex` or `--engine lualatex`."
                .into(),
        );
    }
    if lower.contains("fontspec") && lower.contains("xetex or luatex") {
        return Some(
            "fontspec needs a Unicode engine. Use `--engine xelatex` or `--engine lualatex`."
                .into(),
        );
    }
    if lower.contains("missing $ inserted") {
        return Some(
            "A math symbol (_ ^ \\alpha ...) is used outside math mode, or a $ is unbalanced."
                .into(),
        );
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_file_line_error() {
        let (f, l, m) = split_file_line_error("./main.tex:5: Undefined control sequence.").unwrap();
        assert_eq!((f, l, m), ("./main.tex", 5, "Undefined control sequence."));
        assert!(split_file_line_error("Package: foo 2020/01/01: x").is_none());
        assert!(
            split_file_line_error("LaTeX Warning: Reference `x' undefined on input line 5.")
                .is_none()
        );
        let (f, l, _) =
            split_file_line_error("C:\\docs\\main.tex:12: Missing $ inserted.").unwrap();
        assert_eq!((f, l), ("C:\\docs\\main.tex", 12));
    }

    #[test]
    fn parses_file_line_error_block() {
        let log = "This is pdfTeX\n./main.tex:5: Undefined control sequence.\nl.5 \\foo\n       bar\n\n./main.tex:5: Emergency stop.\n";
        let d = parse_log(log);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].file.as_deref(), Some("main.tex"));
        assert_eq!(d[0].line, Some(5));
        assert_eq!(d[0].context[0], "l.5 \\foo");
        assert!(d[0].hint.is_some());
    }

    #[test]
    fn parses_classic_bang_errors() {
        let log = "! Undefined control sequence.\n<recently read> \\x\n\nl.9 \\x\n   y\n\n! ==> Fatal error occurred, no output PDF file produced!\n";
        let d = parse_log(log);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].line, Some(9));
        assert_eq!(d[0].file, None);
    }

    #[test]
    fn hints_for_missing_package() {
        let log = "./main.tex:3: LaTeX Error: File `foo.sty' not found.\n";
        let d = parse_log(log);
        assert!(d[0].hint.as_ref().unwrap().contains("tlmgr install foo"));
    }

    #[test]
    fn counts_warnings() {
        let log = "LaTeX Warning: Label `a' multiply defined.\nPackage hyperref Warning: Token not allowed.\nOverfull \\hbox (1pt too wide)\n";
        assert_eq!(count_warnings(log), 2);
    }
}
