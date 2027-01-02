import { retry } from "./retry";

declare function createItem(input: Record<string, unknown>): Promise<void>;

export async function suppressedCase(draft: Record<string, unknown>) {
  // no-mistakes-disable-next-line no-fresh-idempotency-key-in-retry -- backend deduplicates by payload hash
  await retry(() => createItem({ ...draft, idempotencyKey: crypto.randomUUID() }));
}
