import { beginTransaction } from "./db";

const notifyAsync = async (url: string) => fetch(url);
const notifySync = (url: string) => fetch(url);
const notifyChain = (url: string) => notifySync(url);

export async function conciseArrows(url: string) {
  await using query = await beginTransaction();
  await notifyAsync(url);
  await notifySync(url);
  await notifyChain(url);
  await query.commit();
}

export async function conciseArrowsInCallback(
  url: string,
  runWithTransaction: (opts: undefined, fn: (q: (sql: string) => Promise<void>) => Promise<void>) => Promise<void>,
) {
  await runWithTransaction(undefined, async () => {
    await notifyAsync(url);
    await notifyChain(url);
  });
}
