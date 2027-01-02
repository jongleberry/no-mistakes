import { randomUUID as makeUuid } from "node:crypto";
import { withRetry } from "./barrel";
import { nextId } from "./ids";
import { runTask } from "./wrapped-retry";

declare function createItem(input: Record<string, unknown>): Promise<void>;

function buildKey(): string {
  return makeUuid();
}

export async function aliasedViaBarrelAndLocal() {
  const gen = crypto.randomUUID;
  await withRetry(() => {
    const key = gen();
    return createItem({ idempotencyKey: key });
  });
}

export async function aliasedViaHelperAndOptionsObject() {
  await runTask("create", {
    task: () => createItem({ idempotencyKey: buildKey() }),
  });
}

export async function aliasedViaModuleProducer() {
  await withRetry(() => createItem({ idempotencyKey: `req-${nextId()}` }));
}
