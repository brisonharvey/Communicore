use crate::types::{LauncherAction, LauncherActionType, LauncherCategory, LauncherItem};
use std::io::Write;
use std::process::{Command, Stdio};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpellOutcome {
    Correct,
    Suggestions(Vec<String>),
    Unknown,
}

pub fn parse_aspell_output(stdout: &str) -> SpellOutcome {
    for line in stdout.lines().skip(1) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('*') || trimmed.starts_with('+') || trimmed.starts_with('-') {
            return SpellOutcome::Correct;
        }
        if trimmed.starts_with('&') {
            if let Some((_, list_part)) = trimmed.split_once(':') {
                let suggestions: Vec<String> = list_part
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .take(10)
                    .map(String::from)
                    .collect();
                if !suggestions.is_empty() {
                    return SpellOutcome::Suggestions(suggestions);
                }
            }
            return SpellOutcome::Unknown;
        }
        if trimmed.starts_with('#') {
            return SpellOutcome::Unknown;
        }
    }
    SpellOutcome::Unknown
}

pub fn check_spelling(raw_word: &str) -> Vec<LauncherItem> {
    let word = raw_word.trim();
    if word.is_empty() {
        return vec![LauncherItem {
            id: "spell:hint".to_string(),
            category: LauncherCategory::Spell,
            title: "Offline Spell Check".to_string(),
            subtitle: Some("Type `spell <word>` (uses local aspell) · ↵ Copy correction".to_string()),
            icon: None,
            score: 940,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Execute,
                payload: "spell:noop".to_string(),
            },
        }];
    }

    if word.len() > 64 || !word.chars().all(|c| c.is_alphabetic() || c == '\'' || c == '-') {
        return vec![LauncherItem {
            id: "spell:invalid".to_string(),
            category: LauncherCategory::Spell,
            title: format!("Enter a single word to spell-check: \"{word}\""),
            subtitle: Some("Only letters, hyphens, and apostrophes are supported".to_string()),
            icon: None,
            score: 900,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Execute,
                payload: "spell:noop".to_string(),
            },
        }];
    }

    let mut child = match Command::new("aspell")
        .arg("-a")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(c) => c,
        Err(_) => {
            return vec![LauncherItem {
                id: "spell:missing".to_string(),
                category: LauncherCategory::Spell,
                title: "aspell is not installed".to_string(),
                subtitle: Some("Install with `sudo apt install aspell aspell-en`".to_string()),
                icon: None,
                score: 900,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Copy,
                    payload: "sudo apt install aspell aspell-en".to_string(),
                },
            }];
        }
    };

    if let Some(mut stdin) = child.stdin.take() {
        let _ = writeln!(stdin, "^{word}");
    }
    let Ok(output) = child.wait_with_output() else {
        return Vec::new();
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    match parse_aspell_output(&stdout) {
        SpellOutcome::Correct => vec![LauncherItem {
            id: format!("spell:ok:{word}"),
            category: LauncherCategory::Spell,
            title: format!("{word} — Spelled Correctly"),
            subtitle: Some("Verified via local aspell · ↵ Copy word".to_string()),
            icon: None,
            score: 980,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Copy,
                payload: word.to_string(),
            },
        }],
        SpellOutcome::Suggestions(list) => list
            .into_iter()
            .enumerate()
            .map(|(idx, sug)| LauncherItem {
                id: format!("spell:sug:{sug}"),
                category: LauncherCategory::Spell,
                title: sug.clone(),
                subtitle: Some(format!("Suggestion for \"{word}\" · ↵ Copy")),
                icon: None,
                score: 970 - idx as i32,
                requires_confirm: None,
                action: LauncherAction {
                    action_type: LauncherActionType::Copy,
                    payload: sug,
                },
            })
            .collect(),
        SpellOutcome::Unknown => vec![LauncherItem {
            id: format!("spell:none:{word}"),
            category: LauncherCategory::Spell,
            title: format!("No spelling suggestions for \"{word}\""),
            subtitle: Some("Not found in local aspell dictionary".to_string()),
            icon: None,
            score: 900,
            requires_confirm: None,
            action: LauncherAction {
                action_type: LauncherActionType::Execute,
                payload: "spell:noop".to_string(),
            },
        }],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_aspell_correct_and_suggestions() {
        assert_eq!(
            parse_aspell_output("@(#) International Ispell Version 3.1.20\n*\n"),
            SpellOutcome::Correct
        );
        assert_eq!(
            parse_aspell_output(
                "@(#) International Ispell Version 3.1.20\n& teh 5 0: the, tea, ten\n"
            ),
            SpellOutcome::Suggestions(vec!["the".into(), "tea".into(), "ten".into()])
        );
        assert_eq!(
            parse_aspell_output("@(#) International Ispell Version 3.1.20\n# xyzzyq 0\n"),
            SpellOutcome::Unknown
        );
    }
}
