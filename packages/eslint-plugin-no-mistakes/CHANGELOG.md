# Changelog

## Unreleased

### Breaking changes

`react-no-use-promise-resolve`, `react-no-nullish-react-node`,
`nextjs-no-manual-script-tags`, and `server-require-nullable-fetch-wrapper`
now report `unanalyzable` when a binding cannot be traced. Set
`unanalyzable: "ignore"` on that rule to restore the previous silence.
