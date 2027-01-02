import { retry } from "./retry";

declare function createItem(input: Record<string, unknown>): Promise<void>;
declare function buildPayload(id: string): Record<string, unknown>;
declare function runWith(fn: () => string): void;

export async function opaqueCallback(handler: () => Promise<void>) {
  await retry(handler);
}

export async function dynamicKey(fieldName: string) {
  await retry(() => createItem({ [fieldName]: crypto.randomUUID() }));
}

export async function conditionalFallback(draft: { idempotencyKey?: string }) {
  await retry(() =>
    createItem({ idempotencyKey: draft.idempotencyKey ?? crypto.randomUUID() }),
  );
}

export async function spreadCall() {
  await retry(() => createItem({ ...buildPayload(crypto.randomUUID()) }));
}

export async function producerEscape() {
  await retry(() => {
    runWith(crypto.randomUUID);
    return Promise.resolve();
  });
}
