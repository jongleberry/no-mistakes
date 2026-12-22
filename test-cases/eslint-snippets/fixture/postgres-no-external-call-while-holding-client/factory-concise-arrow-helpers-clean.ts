import { beginTransaction } from "./db";

const notifyAsync = async (url: string) => fetch(url);
const notifyChain = (url: string) => notifyAsync(url);
const runTxQuery = (query: (sql: string) => Promise<void>) => query("SELECT 1");
const fireAndForget = (url: string) => {
  fetch(url);
};

export async function conciseArrowsClean(url: string) {
  await using query = await beginTransaction();
  await runTxQuery(query);
  await fireAndForget(url);
  await query.commit();
  await notifyAsync(url);
  await notifyChain(url);
}
