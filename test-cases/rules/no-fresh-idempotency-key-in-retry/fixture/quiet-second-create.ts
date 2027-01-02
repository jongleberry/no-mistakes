import { retry } from "./retry";

declare function createItem(input: Record<string, unknown>): Promise<void>;

export async function deliberateSecondCreate(draft: Record<string, unknown>) {
  const firstKey = crypto.randomUUID();
  await retry(() => createItem({ ...draft, idempotencyKey: firstKey }));
  const secondKey = crypto.randomUUID();
  await retry(() => createItem({ ...draft, idempotencyKey: secondKey }));
}
