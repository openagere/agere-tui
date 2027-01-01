//! Path scrubbing and environmental fault filtering.

use agere_tui::observability::is_environmental;
use agere_tui::observability::scrub::scrub_paths;

#[test]
fn keeps_the_basename_of_a_posix_path() {
    assert_eq!(
        scrub_paths("failed to open /Users/paul/code/agere/main.rs"),
        "failed to open [Filtered]/main.rs"
    );
}

#[test]
fn collapses_a_bare_home_root() {
    assert_eq!(scrub_paths("/Users/bob"), "[Filtered]");
    assert_eq!(scrub_paths("/home/paul"), "[Filtered]");
    assert_eq!(scrub_paths("/Users/bob/"), "[Filtered]/");
}

/// The lookbehind is `(?<![\w\\/])`, so a path glued to `=` or `:` still matches.
#[test]
fn scrubs_a_path_glued_to_a_key() {
    assert_eq!(scrub_paths("cwd=/Users/paul"), "cwd=[Filtered]");
    assert_eq!(scrub_paths("HOME=/Users/johndoe"), "HOME=[Filtered]");
    assert_eq!(
        scrub_paths("path:/Users/me/app.py"),
        "path:[Filtered]/app.py"
    );
}

#[test]
fn collapses_a_windows_home_root() {
    assert_eq!(scrub_paths(r"C:\Users\bob"), "[Filtered]");
    assert_eq!(
        scrub_paths(r"C:\Users\paul\agere.log"),
        "[Filtered]/agere.log"
    );
}

/// Components may contain spaces, which whitespace tokenizing would split.
#[test]
fn scrubs_a_path_containing_spaces() {
    assert_eq!(
        scrub_paths("/Users/john doe/file.txt"),
        "[Filtered]/file.txt"
    );
    assert_eq!(
        scrub_paths("~/Documents/My Files/report.pdf"),
        "[Filtered]/report.pdf"
    );
}

/// A path must not start mid-word, so `foo/Users/bob` is not a match.
#[test]
fn leaves_non_paths_alone() {
    assert_eq!(
        scrub_paths("connection reset by peer"),
        "connection reset by peer"
    );
    assert_eq!(scrub_paths("foo/Users/bob"), "foo/Users/bob");
    assert_eq!(scrub_paths("a/b/c"), "a/b/c");
}

#[test]
fn scrubs_each_quoted_token_separately() {
    assert_eq!(
        scrub_paths("copy '/tmp/a.txt' to '/tmp/b.txt'"),
        "copy '[Filtered]/a.txt' to '[Filtered]/b.txt'"
    );
}

/// EPIPE, EIO and ENOSPC on Unix; the closed-pipe and no-resources codes on Windows.
#[test]
fn treats_terminal_and_disk_faults_as_environmental() {
    #[cfg(unix)]
    let codes = [32, 5, 28];
    #[cfg(windows)]
    let codes = [233, 1450];
    for code in codes {
        let error =
            anyhow::Error::from(std::io::Error::from_raw_os_error(code)).context("draw frame");
        assert!(is_environmental(&error), "errno {code} should be filtered");
    }
}

#[test]
fn treats_running_out_of_memory_as_environmental() {
    let error = anyhow::Error::from(std::io::Error::from(std::io::ErrorKind::OutOfMemory))
        .context("spawn worker");
    assert!(is_environmental(&error));
}

#[test]
fn reports_real_faults() {
    assert!(!is_environmental(&anyhow::anyhow!("protocol error")));
    let not_found = anyhow::Error::from(std::io::Error::from_raw_os_error(2));
    assert!(!is_environmental(&not_found));
}
