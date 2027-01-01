function retry<T>(fn: () => Promise<T>): Promise<T> {
  return fn();
}

declare function createItem(input: Record<string, unknown>): Promise<void>;

export async function unconfiguredRetryName(draft: Record<string, unknown>) {
  await retry(() => createItem({ ...draft, idempotencyKey: crypto.randomUUID() }));
}
