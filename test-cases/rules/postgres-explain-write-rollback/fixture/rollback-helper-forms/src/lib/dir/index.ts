import type { Tx } from "../make";

export async function withDir(fn: (tx: Tx) => Promise<void>) {
  await fn({ query: async () => ({}) });
}
