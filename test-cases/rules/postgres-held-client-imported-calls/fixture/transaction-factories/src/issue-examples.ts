import { beginTransaction, runWithTransaction } from "./db";

export async function completeOrder(id: string) {
  await using query = await beginTransaction();
  await query("UPDATE orders SET state = 'done' WHERE id = $1", [id]);
  await fetch("https://example.invalid/purge");
  await query.commit();
}

export async function completeOrderClean(id: string) {
  await using query = await beginTransaction();
  await query("UPDATE orders SET state = 'done' WHERE id = $1", [id]);
  await query.commit();
  await fetch("https://example.invalid/purge");
}

export async function blockIssueExample(url: string) {
  {
    await using query = await beginTransaction();
    await fetch(url);
    await query("SELECT 1");
  }
}

export async function blockIssueClean(url: string) {
  {
    await using query = await beginTransaction();
    await query("SELECT 1");
  }
  await fetch(url);
}

export async function callbackIssueExample(url: string) {
  await runWithTransaction(undefined, async (query) => {
    await query("SELECT 1");
    await fetch(url);
  });
}

export async function callbackIssueClean(url: string) {
  await runWithTransaction(undefined, async (query) => {
    await query("SELECT 1");
  });
  await fetch(url);
}
