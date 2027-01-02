import { randomUUID } from "node:crypto";
import { retry } from "./retry";

declare function createItem(input: Record<string, unknown>): Promise<void>;

export async function tracingIdsOnly(draft: Record<string, unknown>, idempotencyKey: string) {
  await retry(() =>
    createItem({
      ...draft,
      idempotencyKey,
      traceId: crypto.randomUUID(),
      requestId: randomUUID(),
    }),
  );
}
