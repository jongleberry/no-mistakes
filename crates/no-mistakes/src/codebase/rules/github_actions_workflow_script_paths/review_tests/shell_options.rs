use super::super::scripts::{scan_run, WorkingDir};
use super::{dirs, invocation, scan_script};

#[test]
fn ruby_octal_clusters_and_bash_option_boundaries_cover_edges() {
    let hits = scan_script(
        "ruby -w00I lib scripts/build.rb\nruby -1I scripts/raw.rb\nruby --I scripts/dash.rb\nbash --init-file /dev/null -O lastpipe -c ': | cd scripts; ./init.sh'\nbash - scripts/ignored.sh\n",
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(hits.iter().any(invocation("scripts/build.rb")), "{hits:?}");
    assert!(hits.iter().any(invocation("scripts/raw.rb")), "{hits:?}");
    assert!(hits.iter().any(invocation("scripts/dash.rb")), "{hits:?}");
    assert!(hits.iter().any(invocation("scripts/init.sh")), "{hits:?}");
    let unclosed = scan_run(
        "bash scripts/unclosed.sh\n",
        Some("bash \"-e {0}"),
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        unclosed.iter().any(invocation("scripts/unclosed.sh")),
        "{unclosed:?}"
    );
    let win_nested = scan_run(
        ": | cd scripts\n./win.sh\n",
        Some(r#"C:\msys64\usr\bin\bash --rcfile "a'b" -O lastpipe {0}"#),
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        win_nested.iter().any(invocation("scripts/win.sh")),
        "{win_nested:?}"
    );
    let empty_rcfile = scan_run(
        ": | cd scripts\n./empty-rc.sh\n",
        Some("bash --rcfile \"\" -O lastpipe {0}"),
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        empty_rcfile.iter().any(invocation("scripts/empty-rc.sh")),
        "{empty_rcfile:?}"
    );
}

#[test]
fn shell_tokens_follow_process_start_info_escaped_quotes() {
    let escaped_quote = scan_run(
        ": | cd scripts\n./esc.sh\n",
        Some(r#"bash --rcfile a\"b -O lastpipe {0}"#),
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        escaped_quote.iter().any(invocation("scripts/esc.sh")),
        "{escaped_quote:?}"
    );
    let trailing_slash = scan_run(
        ": | cd scripts\n./slash.sh\n",
        Some(r#"bash --rcfile "a\\" -O lastpipe {0}"#),
        WorkingDir::Known(String::new()),
        &dirs(),
    );
    assert!(
        trailing_slash.iter().any(invocation("scripts/slash.sh")),
        "{trailing_slash:?}"
    );
}
