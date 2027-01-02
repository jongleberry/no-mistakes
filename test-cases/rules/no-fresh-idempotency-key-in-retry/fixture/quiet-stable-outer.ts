import { retry } from "./retry";

declare function createItem(input: Record<string, unknown>): Promise<void>;

export async function stableOuterKey(draft: Record<string, unknown>) {
  const idempotencyKey = crypto.randomUUID();
  await retry(() => createItem({ ...draft, idempotencyKey }));
}
