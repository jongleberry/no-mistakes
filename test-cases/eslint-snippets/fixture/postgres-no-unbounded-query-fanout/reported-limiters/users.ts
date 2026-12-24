import { query } from "@example/db";
import { limit, retry } from "./limits";

export const limited = (ids: string[]) =>
  Promise.all(ids.map((id) => limit(() => query("SELECT 1", [id])))); // unanalyzable

export const retried = (ids: string[], first: Promise<unknown>) =>
  Promise.all([first, ...ids.map((id) => retry(() => query("SELECT 1", [id])))]); // unanalyzable

export const direct = (ids: string[]) => Promise.all(ids.map((id) => query("SELECT 1", [id]))); // report

// One finding, for the query that has no limit.
export const oneOutside = (ids: string[], names: string[]) =>
  Promise.all([ // report
    ...ids.map((id) => limit(() => query("SELECT 1", [id]))),
    ...names.map((name) => query("SELECT 1", [name])),
  ]);

export async function stored(ids: string[]) {
  const tasks = ids.map((id) => limit(() => query("SELECT 1", [id])));
  return Promise.all(tasks); // unanalyzable
}

export const withoutQuery =(ids: string[]) =>
  Promise.all(ids.map((id) => limit(() => id.length)));

async function runBatch(items: string[], update: (id: string) => unknown) {
  await Promise.all(items.map((id) => update(id)));
}
export const helperLimited = (ids: string[]) =>
  runBatch(ids, (id) => limit(() => query("SELECT 1", [id]))); // unanalyzable
