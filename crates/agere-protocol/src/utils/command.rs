//! Display titles for shell commands: a known wrapper's inner command, never a parse.

use std::borrow::Cow;

/// The title a shell command shows as: a known wrapper's inner command, a leading `cd` dropped,
/// three or more `&&` steps folded to the first and a count. Anything else comes back as it is.
pub fn display_title(command: &str) -> String {
    let command = command.trim();
    if command.contains(['\r', '\n']) {
        return command.to_owned();
    }
    let Some((inner, wsl)) = unwrap(command) else {
        return fold_steps(strip_cd(command)).into_owned();
    };
    let title = fold_steps(strip_cd(inner.trim()));
    if wsl {
        format!("WSL · {title}")
    } else {
        title.into_owned()
    }
}

/// Only unwrap a single quoted payload after a known invocation.
fn unwrap(command: &str) -> Option<(Cow<'_, str>, bool)> {
    let quote = command.chars().last()?;
    if !matches!(quote, '\'' | '"') {
        return None;
    }
    let last = command.len() - 1;
    for (open, _) in command[..last].match_indices(quote) {
        let words = &command[..open];
        if !words.ends_with(char::is_whitespace) {
            continue;
        }
        let inner = &command[open + 1..last];
        if quote == '\'' && inner.contains('\'') {
            continue;
        }
        let words: Vec<&str> = words.split_whitespace().collect();
        let wsl = is_wsl(&words);
        if !wsl && !is_shell(&words) && !is_powershell(&words) && !is_cmd(&words) {
            continue;
        }
        let inner = match quote {
            '"' if inner.contains('"') && (wsl || is_shell(&words)) => {
                match unescape_backslash_quotes(inner) {
                    Some(unescaped) => unescaped,
                    None => continue,
                }
            }
            '"' if inner.contains('"') => {
                let unescaped = inner.replace("\"\"", "\"");
                if unescaped.matches('"').count() * 2 != inner.matches('"').count() {
                    continue;
                }
                Cow::Owned(unescaped)
            }
            _ => Cow::Borrowed(inner),
        };
        if !inner.trim().is_empty() {
            return Some((inner, wsl));
        }
    }
    None
}

fn is_wsl(words: &[&str]) -> bool {
    let Some(rest) = strip(words, |w| {
        w.eq_ignore_ascii_case("wsl") || w.eq_ignore_ascii_case("wsl.exe")
    }) else {
        return false;
    };
    let rest = match rest {
        [flag, _, ..] if flag.eq_ignore_ascii_case("-d") => &rest[2..],
        _ => rest,
    };
    let rest = match rest {
        [dash, ..] if *dash == "--" => &rest[1..],
        _ => rest,
    };
    shell_with(rest, |w| {
        w.eq_ignore_ascii_case("bash") || w.eq_ignore_ascii_case("sh")
    })
}

fn is_shell(words: &[&str]) -> bool {
    shell_with(words, |w| {
        matches!(w.to_ascii_lowercase().as_str(), "bash" | "sh" | "zsh")
    })
}

/// `[shell, -lc|-c]`, or `[shell, -l, -c]`.
fn shell_with(words: &[&str], shell: impl Fn(&str) -> bool) -> bool {
    match words {
        [name, flag] => shell(name) && matches!(flag.to_ascii_lowercase().as_str(), "-lc" | "-c"),
        [name, login, flag] => {
            shell(name) && login.eq_ignore_ascii_case("-l") && flag.eq_ignore_ascii_case("-c")
        }
        _ => false,
    }
}

fn is_powershell(words: &[&str]) -> bool {
    let Some(rest) = strip(words, |w| {
        matches!(
            w.to_ascii_lowercase().as_str(),
            "powershell" | "powershell.exe" | "pwsh" | "pwsh.exe"
        )
    }) else {
        return false;
    };
    matches!(rest.last(), Some(flag) if flag.eq_ignore_ascii_case("-command"))
        && rest[..rest.len() - 1].iter().all(|w| {
            matches!(
                w.to_ascii_lowercase().as_str(),
                "-noprofile" | "-noninteractive" | "-nologo"
            )
        })
}

fn is_cmd(words: &[&str]) -> bool {
    let Some(rest) = strip(words, |w| {
        w.eq_ignore_ascii_case("cmd") || w.eq_ignore_ascii_case("cmd.exe")
    }) else {
        return false;
    };
    matches!(rest, [flag] if flag.eq_ignore_ascii_case("/c"))
        || matches!(rest, [quiet, flag] if quiet.eq_ignore_ascii_case("/d") && flag.eq_ignore_ascii_case("/c"))
}

fn strip<'a>(words: &'a [&'a str], head: impl Fn(&str) -> bool) -> Option<&'a [&'a str]> {
    match words {
        [first, rest @ ..] if head(first) => Some(rest),
        _ => None,
    }
}

/// `cd <dir> && <rest>` reads as `<rest>`: the directory is the wrapper's business.
fn strip_cd(command: &str) -> &str {
    let Some(rest) = command
        .strip_prefix("cd ")
        .or_else(|| command.strip_prefix("cd\t"))
    else {
        return command;
    };
    let rest = rest.trim_start();
    let end = match rest.chars().next() {
        Some(quote @ ('"' | '\'')) => rest[1..].find(quote).map(|close| close + 2),
        Some(_) => Some(rest.find(char::is_whitespace).unwrap_or(rest.len())),
        None => None,
    };
    let Some(end) = end else {
        return command;
    };
    match rest[end..]
        .trim_start()
        .strip_prefix("&&")
        .map(str::trim_start)
    {
        Some(after) if !after.is_empty() && !after.starts_with('&') => after,
        _ => command,
    }
}

/// Summarize simple chains only. Leave shell syntax we cannot safely split intact.
fn fold_steps(command: &str) -> Cow<'_, str> {
    let Some(steps) = split_steps(command) else {
        return Cow::Borrowed(command);
    };
    if steps.len() < 3 {
        return Cow::Borrowed(command);
    }
    let (head, rest) = if is_printf_label(steps[0]) {
        (steps[1], steps.len() - 2)
    } else {
        (steps[0], steps.len() - 1)
    };
    let noun = if rest == 1 { "step" } else { "steps" };
    Cow::Owned(format!("{head} … +{rest} {noun}"))
}

fn is_printf_label(step: &str) -> bool {
    let Some(rest) = step.strip_prefix("printf ") else {
        return false;
    };
    let label = rest
        .strip_prefix('\'')
        .and_then(|s| s.strip_suffix("='"))
        .or_else(|| rest.strip_prefix('"').and_then(|s| s.strip_suffix("=\"")));
    label.is_some_and(|label| {
        !label.is_empty() && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

fn unescape_backslash_quotes(inner: &str) -> Option<Cow<'_, str>> {
    let bytes = inner.as_bytes();
    for (index, &byte) in bytes.iter().enumerate() {
        if byte == b'"' {
            let slashes = bytes[..index]
                .iter()
                .rev()
                .take_while(|&&b| b == b'\\')
                .count();
            if slashes % 2 == 0 {
                return None;
            }
        }
    }
    Some(Cow::Owned(inner.replace("\\\"", "\"")))
}

fn split_steps(command: &str) -> Option<Vec<&str>> {
    let mut steps = Vec::new();
    let mut quote = None;
    let mut start = 0;
    let mut chars = command.char_indices();
    while let Some((index, ch)) = chars.next() {
        match quote {
            _ if matches!(ch, '\\' | '`') => return None,
            Some(open) if open == ch => quote = None,
            Some(_) => {}
            None if matches!(ch, '\'' | '"') => quote = Some(ch),
            None if ch == '&' && command.as_bytes().get(index + 1) == Some(&b'&') => {
                steps.push(command[start..index].trim());
                chars.next();
                start = index + 2;
            }
            None if matches!(ch, '(' | ')' | '|' | ';' | '#' | '&') => return None,
            _ => {}
        }
    }
    steps.push(command[start..].trim());
    (quote.is_none() && steps.iter().all(|step| !step.is_empty())).then_some(steps)
}
