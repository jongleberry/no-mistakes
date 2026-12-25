# `declared-payload-compatibility`

## Why and when

Checks explicit producer and consumer JSON Schema declarations directionally:
every value permitted by the producer must be accepted by the consumer. This
helps independently compiled HTTP clients/servers and queue producers/workers
keep their declared payloads compatible. It checks declarations only; it does
not prove endpoints use those declarations or infer actual runtime payloads.

## What it catches

Reports renamed or optional producer fields required by a consumer, narrowed
consumer enums, nested type drift, and incompatible object/array declarations.
A valid schema form that the rule cannot compare is not evidence of a mismatch,
so it follows the configured `unanalyzable` policy. A broken document or a
malformed declaration of a shape the rule reads always fails. The rule is not a
JSON Schema validator, so it does not check the other keywords.

## Valid example

This producer and consumer are compatible:

```json
// api/payloads.json
{
  "notification": {
    "type": "object",
    "properties": {"userId": {"type": "string"}},
    "required": ["userId"],
    "additionalProperties": false
  }
}
// worker/payloads.json
{
  "notification": {
    "type": "object",
    "properties": {"userId": {"type": "string"}},
    "required": ["userId"],
    "additionalProperties": false
  }
}
```

## Counterexample

Renaming only the producer property to `accountId` is a counterexample:

```json
// api/payloads.json
{
  "notification": {
    "type": "object",
    "properties": {"accountId": {"type": "string"}},
    "required": ["accountId"],
    "additionalProperties": false
  }
}
// worker/payloads.json
{
  "notification": {
    "type": "object",
    "properties": {"userId": {"type": "string"}},
    "required": ["userId"],
    "additionalProperties": false
  }
}
```

The consumer still requires `userId`, which the producer no longer guarantees.
Fix both declarations and their implementations together, or preserve the old
field until the consumer migration finishes. Making the producer field optional
also fails when the consumer requires it. A response contract reverses the
application roles: the server produces and the client consumes.

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/declared-payload-compatibility.md).
