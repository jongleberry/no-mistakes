import { query } from "@example/db";
import { limit } from "./limits";

type Started = Promise<unknown>;

export const direct = (ids: string[]) => Promise.all(ids.map((id) => query("SELECT 1", [id]))); // report

export const spread = (ids: string[], first: Started) =>
  Promise.all([first, ...ids.map((id) => query("SELECT 1", [id]))]); // report

export const spreadExecutor = (sql: string[], first: Started) =>
  Promise.all([first, ...sql.map(query)]); // report

export const spreadTwice = (ids: string[], names: string[]) =>
  Promise.all([...ids.map((id) => id.length), ...names.map((name) => query("SELECT 1", [name]))]); // report

export const spreadInside = (ids: string[], first: Started) =>
  Promise.all([...[first, ...ids.map((id) => query("SELECT 1", [id]))]]); // report

export const spreadCast = (ids: string[]) =>
  Promise.all([...(ids.map((id) => query("SELECT 1", [id])) as Started[])]); // report

export const spreadForwarded = (ids: string[]) =>
  Promise.all.call(Promise, [...ids.map.call(ids, (id) => query("SELECT 1", [id]))]); // report

export const spreadBounded = (first: Started) =>
  Promise.all([first, ...["a", "b"].map((id) => query("SELECT 1", [id]))]);

export const spreadLimited = (ids: string[], first: Started) =>
  Promise.all([first, ...ids.map((id) => limit(() => query("SELECT 1", [id])))]);

// One finding, for the query that has no limit.
export const oneOutside = (ids: string[], names: string[]) =>
  Promise.all([ // report
    ...ids.map((id) => limit(() => query("SELECT 1", [id]))),
    ...names.map((name) => query("SELECT 1", [name])),
  ]);

export const spreadValues = (ids: string[], first: Started) =>
  Promise.all([first, ...ids.map((id) => id.length)]);

export const listed = (first: Started) => Promise.all([first, query("SELECT 1"), query("SELECT 2")]);

// Each inner array is a value, so nothing waits for its queries.
export const nestedArray = (ids: string[]) =>
  Promise.all([ids.map((id) => query("SELECT 1", [id]))]);

async function runBatch(items: string[], first: Started, update: (id: string) => unknown) {
  await Promise.all([first, ...items.map((id) => update(id))]);
}
export const helper = (ids: string[], first: Started) =>
  runBatch(ids, first, (id) => query("SELECT 1", [id])); // report
