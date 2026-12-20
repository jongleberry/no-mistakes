# `no-mistakes/restricted-member-reads`

## Why

A test can replace a live method safely while reading it can expose the original implementation. Plain writes and deletion are allowed. Updates, compound assignments, extraction and destructuring read the member.

An exception can pin the local import and the top-level constant that supplies a call argument or constructor option. This keeps an equal inline value or a shadowed name outside the audited call.

## Disallowed

```ts
rack.unseal();
```

## Allowed

```ts
rack.unseal = fake;
```

## Related rules

- [`forbidden-member-chains`](forbidden-member-chains.md)

## Options

List property names in `members`. Each `allowCalls` entry requires an exact `file` relative to the linter working directory, `member`, module `source`, original `imported` name and literal `value`. Set `local` to require the exact local import name on the call or constructor. Set `constant` to require a specific top-level const identifier for the argument or option. Inline values, aliases and shadowing declarations cannot substitute for that binding. Both constraints are optional. Strings may use substitution-free templates. Without `option`, call the import directly with that literal or a const holding it. With `option`, call with no arguments on a const constructed via new with one object argument. The last effective option must match. An unknown later spread prevents the exception. A const options object must have no getters. Earlier runtime uses must be object spreads, since other uses could change its properties. Optional calls and extracted methods never qualify. Set `message` to customize the diagnostic.

```json
{
  "no-mistakes/restricted-member-reads": [
    "error",
    {
      "members": [
        "unseal"
      ],
      "allowCalls": [
        {
          "file": "bench.ts",
          "member": "unseal",
          "source": "ceramics",
          "imported": "Kiln",
          "value": "cold"
        },
        {
          "file": "bench.ts",
          "member": "unseal",
          "source": "ceramics",
          "imported": "Kiln",
          "option": "heat",
          "value": 0
        }
      ]
    }
  ]
}
```

## Fix

Replace the property directly or use the approved helper.

## Suppression

Use `no-mistakes-disable-file`, `no-mistakes-disable-line` or `no-mistakes-disable-next-line`.

```ts
// no-mistakes-disable-next-line restricted-member-reads -- isolated demonstration
rack.unseal();
```
