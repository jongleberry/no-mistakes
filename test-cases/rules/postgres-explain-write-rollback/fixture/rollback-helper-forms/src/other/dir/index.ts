import type { Tx } from "../../lib/make";

export async function withDir(fn: (tx: Tx) => Promise<void>) {
  await fn({ query: async () => ({}) });
}
