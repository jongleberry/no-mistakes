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
