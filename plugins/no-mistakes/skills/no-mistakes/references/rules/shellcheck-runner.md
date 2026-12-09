For `shellcheck-runner`, the shared policy handles a missing executable or a
failed invocation with no recognized diagnostics. If an abnormal exit has
some recognized diagnostics, those findings remain and the policy handles
selected scripts without recognized diagnostics. Use `unanalyzable: report`
(the default), `advise`, or `ignore` to choose whether incomplete analysis
fails, advises, or is skipped; install ShellCheck and repair failed
invocations. Other launcher errors, such as permission denied, are hard errors.
