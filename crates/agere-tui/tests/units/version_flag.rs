//! `-v`/`--version` flag: prints `agere <version>` and exits.

use agere_tui::cli::Cli;
use clap::Parser;
use clap::error::ErrorKind;

#[test]
fn version_flags_display_the_version_before_unknown_args() {
    for (case, args) in [
        ("-v", &["-v"][..]),
        ("--version --bogus", &["--version", "--bogus"]),
    ] {
        let err = Cli::try_parse_from([&["agere-tui"][..], args].concat()).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::DisplayVersion, "{case}");
    }
}

#[test]
fn version_output_format() {
    let err = Cli::try_parse_from(["agere-tui", "--version"]).unwrap_err();
    let rendered = err.to_string();
    assert_eq!(rendered, format!("agere {}\n", env!("CARGO_PKG_VERSION")));
}
