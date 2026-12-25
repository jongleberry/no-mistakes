import { withTx, withAliasTx, unlisted } from "@fixture/tx";
import { pool } from "./db";

export async function byName(url: string) {
  await withTx(pool, async () => {
    await fetch(url);
  });
}

export async function byPath(url: string) {
  await withAliasTx(pool, async () => {
    await fetch(url);
  });
}

// `unlisted` is not configured, so the call is reported inside it.
export async function byNeither(url: string) {
  await unlisted(pool, async () => {
    await fetch(url);
  });
}
