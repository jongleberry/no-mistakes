import { retry } from "./retry";

declare function createItem(input: Record<string, unknown>): Promise<void>;

export async function directField(draft: Record<string, unknown>) {
  await retry(() => createItem({ ...draft, idempotencyKey: crypto.randomUUID() }));
}
