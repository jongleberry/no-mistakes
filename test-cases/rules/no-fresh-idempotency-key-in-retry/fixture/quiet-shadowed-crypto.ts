import { retry } from "./retry";

declare function createItem(input: Record<string, unknown>): Promise<void>;

export async function shadowedCrypto(draft: Record<string, unknown>) {
  const crypto = { randomUUID: () => "constant" };
  await retry(() => createItem({ ...draft, idempotencyKey: crypto.randomUUID() }));
}
