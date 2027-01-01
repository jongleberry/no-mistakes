# `no-mistakes/no-localhost-env-fallback`

## Why

A missing public origin can go unnoticed until a customer opens a sign-in link.
A loopback URL sends the browser to the customer's own machine. Checking only
designated public origins leaves intentional local defaults for databases alone.

## Disallowed

With `PUBLIC_URL` and `*_ORIGIN` selected, either fallback can produce a broken link.

```ts
const portal = process.env.PUBLIC_URL ?? "https://localhost:8443/login";
const images = import.meta.env.MEDIA_ORIGIN || "[::1]:8080";
```

## Allowed

```ts
const portal = process.env.PUBLIC_URL ?? "https://portal.example.org";
const database = process.env.DATABASE_HOST ?? "localhost";
```

## Related rules

[`restricted-member-reads`](restricted-member-reads.md) can restrict direct reads of environment variables.

## Options

Off by default in both presets. Set `names` to case-sensitive variable names.
Only `*` is special and matches zero or more characters. An empty or omitted
list checks nothing. Set `message` to replace the diagnostic.

```json
{
  "no-mistakes/no-localhost-env-fallback": ["error", { "names": ["PUBLIC_URL", "*_ORIGIN"] }]
}
```

The rule checks direct `process.env` and `import.meta.env` reads anywhere in a
`??` or `||` fallback chain and defaults in object declarations. It recognizes
static strings and templates for `localhost`, `127.0.0.1` and `[::1]`, including
HTTP and HTTPS URLs, ports and paths. It skips shadowed globals, dynamic keys,
interpolated URLs and aliases. It reads only the current file.

## Fix

Use the editor suggestion to remove the fallback. Validate the value during
startup and name the missing variable in the error. Set development values in
the local environment. There is no automatic fix.

## Suppression

Use `no-mistakes-disable-line`, `no-mistakes-disable-next-line` or a leading
`no-mistakes-disable-file` for deliberate local defaults.

```ts
// no-mistakes-disable-next-line no-localhost-env-fallback -- local preview server
const preview = process.env.PUBLIC_URL ?? "localhost:8080";
```
