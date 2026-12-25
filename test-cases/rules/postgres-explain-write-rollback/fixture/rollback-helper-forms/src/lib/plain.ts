import type { Tx } from "./make";

export async function withPlain(fn: (tx: Tx) => Promise<void>) {
  await fn({ query: async () => ({}) });
}
