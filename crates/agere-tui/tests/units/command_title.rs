//! Shell command display titles: known wrappers show their inner command, long chains fold.

use agere_protocol::utils::command::display_title;

#[test]
fn known_wrappers_show_their_inner_command() {
    let wsl = "wsl.exe -d Ubuntu-24.04 -- bash -lc 'cargo test'";
    assert_eq!(display_title(wsl), "WSL · cargo test");
    assert_eq!(
        display_title("wsl -- sh -c 'git status'"),
        "WSL · git status"
    );
    assert_eq!(display_title("bash -lc 'cargo check'"), "cargo check");
    assert_eq!(display_title("zsh -c \"ls\""), "ls");
    assert_eq!(
        display_title("powershell.exe -NoProfile -Command \"git status\""),
        "git status"
    );
    assert_eq!(
        display_title(r#"pwsh -NoProfile -NonInteractive -Command "echo ""hi"" ""there""""#),
        r#"echo "hi" "there""#
    );
    assert_eq!(display_title("cmd.exe /c \"dir\""), "dir");
    assert_eq!(display_title("cmd /d /c \"dir\""), "dir");
    assert_eq!(display_title("cmd /D /C \"dir\""), "dir");
}

#[test]
fn a_leading_cd_drops_and_a_long_chain_folds_to_its_first_step() {
    assert_eq!(
        display_title("bash -lc 'cd /project && cargo check'"),
        "cargo check"
    );
    assert_eq!(
        display_title("cd \"$HOME/agere-tui\" && printf 'HEAD=' && git rev-parse --short HEAD"),
        "printf 'HEAD=' && git rev-parse --short HEAD"
    );
    assert_eq!(
        display_title("git rev-parse --short HEAD && git status && git diff && git log"),
        "git rev-parse --short HEAD … +3 steps"
    );
    assert_eq!(
        display_title(
            "wsl.exe -d Ubuntu-24.04 -- bash -lc 'cd \"$HOME/agere-tui\" && git rev-parse --short HEAD && git status && git diff'"
        ),
        "WSL · git rev-parse --short HEAD … +2 steps"
    );
}

#[test]
fn unknown_shapes_stay_as_they_are() {
    let unchanged = [
        "cargo test -p auth",
        r#"bash -lc "git status" "other""#,
        r#"pwsh -Bogus -Command "git status""#,
        "git status && echo 'unfinished && echo later",
        "echo $(a && b && c) && d",
        r"echo a\&& b && c",
        "echo a && && c",
        "echo a && b && c\nd",
        "git status",
        "echo 'single quoted' && echo done",
        "grep \"a && b\" file",
        "bash -lc 'echo \"it'\"'\"'s\"'",
        "wsl.exe -d Ubuntu -- echo hi",
        "bash --norc 'cargo check'",
        "cd /project",
        "cd /project &&",
        "\"",
        "'",
        "bash -lc \"",
        "wsl.exe -d Ubuntu -- bash -lc '",
    ];
    for command in unchanged {
        assert_eq!(display_title(command), command, "{command}");
    }
}

#[test]
fn printf_label_checks_matching_quotes_and_excludes_itself_from_step_count() {
    assert_eq!(
        display_title("printf 'HEAD=' && git rev-parse --short HEAD && git status"),
        "git rev-parse --short HEAD … +1 step"
    );
    assert_eq!(
        display_title("printf \"HEAD=\" && git rev-parse --short HEAD && git status && git diff"),
        "git rev-parse --short HEAD … +2 steps"
    );
    assert_eq!(
        display_title("printf 'FOO=\" && git status && git diff"),
        "printf 'FOO=\" && git status && git diff"
    );
    assert_eq!(
        display_title("printf 'FOO=\" && echo ok && echo done"),
        "printf 'FOO=\" && echo ok && echo done"
    );
    assert_eq!(
        display_title(r#"bash -lc "cd \"/app\" && cargo test""#),
        "cargo test"
    );
}
