//! The interactive picker: `tp` with no argument, or a name that several
//! projects match equally well. Uses fzf when it is installed, otherwise a
//! numbered list and a prompt. Everything goes to stderr and the terminal,
//! since the `tp` function captures stdout.

use crate::config::Project;
use std::io::{self, IsTerminal, Write};
use std::process::{Command, Stdio};

/// Set to skip fzf and always use the numbered prompt.
const NO_FZF_ENV: &str = "TELEPROJ_NO_FZF";

/// Whether the user can be asked: stdin and stderr are a terminal.
pub fn can_prompt() -> bool {
    io::stdin().is_terminal() && io::stderr().is_terminal()
}

/// One line of the picker: the --list index, the name and the path.
fn picker_line(index: usize, project: &Project) -> String {
    format!("{}: {}  ({})", index, project.display_name(), project.path)
}

/// The --list index at the start of a picker line (from fzf) or a typed
/// answer, if it is one of `choices`.
fn parse_choice(text: &str, choices: &[usize]) -> Option<usize> {
    let number = text.trim().split(':').next()?.trim();
    let index = number.parse().ok()?;
    choices.contains(&index).then_some(index)
}

/// Lets the user pick one of `choices` (indices into `projects`, best
/// first). `None` if they cancel.
pub fn pick(projects: &[Project], choices: &[usize], header: &str) -> Option<usize> {
    let lines: Vec<String> = choices
        .iter()
        .map(|&i| picker_line(i, &projects[i]))
        .collect();
    match pick_with_fzf(&lines, header) {
        Some(selected) => selected.and_then(|line| parse_choice(&line, choices)),
        None => pick_with_prompt(&lines, choices, header),
    }
}

/// Runs fzf on `lines`. `None` if fzf can't be used; `Some(None)` if the
/// user cancelled it.
fn pick_with_fzf(lines: &[String], header: &str) -> Option<Option<String>> {
    if std::env::var_os(NO_FZF_ENV).is_some() {
        return None;
    }
    let mut child = Command::new("fzf")
        .args(["--height=40%", "--reverse", "--no-multi", "--prompt=tp> "])
        .arg(format!("--header={}", header))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    if let Some(mut stdin) = child.stdin.take() {
        // fzf may exit before reading everything (e.g. Esc); that's fine
        let _ = stdin.write_all(lines.join("\n").as_bytes());
    }
    let output = child.wait_with_output().ok()?;
    if !output.status.success() {
        return Some(None);
    }
    Some(Some(
        String::from_utf8_lossy(&output.stdout).trim().to_string(),
    ))
}

/// Lists `lines` and asks for an index.
fn pick_with_prompt(lines: &[String], choices: &[usize], header: &str) -> Option<usize> {
    eprintln!("{}:", header);
    for line in lines {
        eprintln!("  {}", line);
    }
    eprint!("Jump to which index? ");
    let _ = io::stderr().flush();

    let mut answer = String::new();
    let read = io::stdin().read_line(&mut answer);
    if !answer.ends_with('\n') {
        // No answer typed (Ctrl-D): end the prompt's line
        eprintln!();
    }
    read.ok()?;
    let choice = parse_choice(&answer, choices);
    if choice.is_none() && !answer.trim().is_empty() {
        eprintln!("'{}' is not one of the listed indices.", answer.trim());
    }
    choice
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::project;

    #[test]
    fn picker_line_shows_index_name_and_path() {
        assert_eq!(
            picker_line(3, &project("/a/blog-app", Some("web"))),
            "3: web  (/a/blog-app)"
        );
    }

    #[test]
    fn parse_choice_reads_fzf_lines_and_typed_indices() {
        let choices = [1, 3];
        assert_eq!(parse_choice("3: web  (/a/blog-app)", &choices), Some(3));
        assert_eq!(parse_choice("1\n", &choices), Some(1));
        assert_eq!(parse_choice("  3  ", &choices), Some(3));
    }

    #[test]
    fn parse_choice_rejects_anything_not_listed() {
        let choices = [1, 3];
        assert_eq!(parse_choice("2", &choices), None);
        assert_eq!(parse_choice("", &choices), None);
        assert_eq!(parse_choice("web", &choices), None);
        assert_eq!(parse_choice("-1", &choices), None);
    }
}
