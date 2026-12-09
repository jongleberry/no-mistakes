Use `bash-empty-array-nounset` with `options.files` for scripts targeting Bash
before 4.4. Use `zsh-readonly-parameter` to catch assignments to `status` in
zsh scripts, and add `options.files` for sourced files without a zsh shebang or
`.zsh` extension. Both rules run in `no-mistakes check` without ShellCheck.
