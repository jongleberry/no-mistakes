import defaults, { retry } from "./retry";
import { callback, generate, tasks } from "./barrel";
import * as operations from "./retry";
import cryptoDefault from "node:crypto";

declare function send(input: unknown): void;
const { retry: again } = operations;
again(() => send({ idempotencyKey: crypto.randomUUID() }));
tasks.retry(() => send({ idempotencyKey: crypto.randomUUID() }));
retry(callback);
retry(() => send({ idempotencyKey: generate() }));
defaults.retry(() => send({ idempotencyKey: crypto.randomUUID() }));
retry(() => send({ idempotencyKey: cryptoDefault.randomUUID() }));

export function submit(stable: string) {
  let action = () => send({ idempotencyKey: crypto.randomUUID() });
  action = () => send({ idempotencyKey: stable });
  retry(action);
  const callbackAlias = callback;
  retry(callbackAlias);
}

import { nextId } from "./ids";
import { fixed } from "./shadow";
retry(() => send({ idempotencyKey: nextId() }));
retry(() => send({ idempotencyKey: fixed() }));
const chained = callback;
retry(chained);
