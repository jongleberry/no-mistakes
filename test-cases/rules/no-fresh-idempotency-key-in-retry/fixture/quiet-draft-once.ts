import { retry } from "./retry";

declare function createItem(input: Record<string, unknown>): Promise<void>;

export async function draftInitializedOnce(input: Record<string, unknown>) {
  const draft = { ...input, idempotencyKey: crypto.randomUUID() };
  await retry(() => createItem(draft));
}

export async function lazyInitInsideRetry(draft: { idempotencyKey?: string }) {
  let key: string | undefined;
  await retry(() => {
    key ??= crypto.randomUUID();
    draft.idempotencyKey ??= crypto.randomUUID();
    return createItem({ ...draft, idempotencyKey: key });
  });
}
