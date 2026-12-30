//! Parses the uninstall commands that programs register.

#[derive(Debug, Clone, PartialEq)]
pub struct Command {
    pub program: String,
    /// Passed on untouched: installers have their own quoting rules.
    pub args: String,
}

/// `exists` resolves unquoted paths with spaces, the way Windows does.
pub fn parse(raw: &str, exists: impl Fn(&str) -> bool) -> Option<Command> {
    let raw = raw.trim();
    let make = |p: &str, a: &str| Command {
        program: p.trim().into(),
        args: a.trim().into(),
    };
    let cmd = if let Some(rest) = raw.strip_prefix('"') {
        let (p, a) = rest.split_once('"')?;
        make(p, a)
    } else {
        raw.char_indices()
            .filter(|(_, c)| *c == ' ')
            .map(|(i, _)| i)
            .chain([raw.len()])
            .find(|&i| exists(&raw[..i]))
            .map(|i| make(&raw[..i], &raw[i..]))
            .or_else(|| {
                // Not on disk by full path (e.g. "MsiExec.exe /X{..}"): split after ".exe".
                let end = raw.to_ascii_lowercase().find(".exe").map(|i| i + 4)?;
                Some(make(&raw[..end], &raw[end..]))
            })?
    };
    (!cmd.program.is_empty()).then(|| fix_msi(cmd))
}

/// Many MSI packages register `/I{GUID}`, which opens "modify" instead of removing.
fn fix_msi(mut c: Command) -> Command {
    let lower = c.program.to_lowercase();
    let file = lower.rsplit('\\').next().unwrap_or_default();
    if matches!(file, "msiexec.exe" | "msiexec") {
        let args = c.args.trim_start();
        if args.get(..2).is_some_and(|p| p.eq_ignore_ascii_case("/i")) {
            c.args = format!("/X{}", &args[2..]);
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(raw: &str, real: &str) -> (String, String) {
        let c = parse(raw, |s| s == real).unwrap();
        (c.program, c.args)
    }

    #[test]
    fn parses_common_forms() {
        let exe = r"C:\Program Files\Foo\unins000.exe";
        let want = (exe.to_string(), "/S".to_string());
        assert_eq!(p(&format!("\"{exe}\" /S"), ""), want);
        assert_eq!(p(&format!("{exe} /S"), exe), want);
        assert_eq!(p(&format!("{exe} /S"), ""), want);
        assert_eq!(
            p("MsiExec.exe /I{AB-1}", ""),
            ("MsiExec.exe".into(), "/X{AB-1}".into())
        );
        assert_eq!(p("MsiExec.exe /X{AB-1}", "").1, "/X{AB-1}");
        assert!(parse("", |_| false).is_none());
        assert!(parse("\"broken", |_| false).is_none());
    }
}
