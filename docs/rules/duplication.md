# `duplication`

## Why and when

Duplicated logic can drift as each copy changes. Enable this rule to find
JavaScript and TypeScript blocks that should share an implementation.

## What it catches

The rule compares prepared OXC tokens within and across selected files.
It ignores formatting and tolerates consistent identifier renaming. Static
property keys, member names, JSX attribute and intrinsic element names, and
literal text distinguish otherwise similar blocks. The similarity of a clone
joined across unmatched lines is the ratio of matched tokens to tokens in the
longer joined span.

## Valid example

```ts
// src/payment.ts
export function validatePayment(order: Order) {
  const id = order.id;
  const amount = order.amount;
  if (!id || amount < 0) {
    throw new Error("Invalid payment");
  }
  return { id, amount };
}
```

## Counterexample

```ts
// src/payment.ts
export function validatePayment(order: Order) {
  const id = order.id;
  const amount = order.amount;
  if (!id || amount < 0) {
    throw new Error("Invalid payment");
  }
  return { id, amount };
}
```

```ts
// src/refund.ts
export function validateRefund(order: Order) {
  const id = order.id;
  const amount = order.amount;
  if (!id || amount < 0) {
    throw new Error("Invalid payment");
  }
  return { id, amount };
}
```

Configuration, options, fix steps, suppression syntax, and effort behavior live in the [skill reference](../../plugins/no-mistakes/skills/no-mistakes/references/rules/duplication.md).
