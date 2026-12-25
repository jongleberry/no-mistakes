import { query } from "@example/db";
import { filterFor } from "@example/sql";

// Each choice is passed plainly, in an object, in a `const` and in a `const` object.
// `wrapped-quiet.mts` has the twins of these cases.
export async function choice(id: string, remove: boolean) {
  await query(remove ? `SELECT ${filterFor(id)}` : `EXPLAIN ANALYZE DELETE FROM jobs WHERE ${filterFor(id)}`);
  await query({ text: remove ? `SELECT ${filterFor(id)}` : `EXPLAIN ANALYZE DELETE FROM jobs WHERE ${filterFor(id)}`, values: [] });
  const text = remove ? `SELECT ${filterFor(id)}` : `EXPLAIN ANALYZE DELETE FROM jobs WHERE ${filterFor(id)}`;
  await query(text);
  await query({ text, values: [] });
  const request = { text: remove ? `SELECT ${filterFor(id)}` : `EXPLAIN ANALYZE DELETE FROM jobs WHERE ${filterFor(id)}`, values: [] };
  await query(request);
}

function jobs(id: string, all: boolean, old: boolean) {
  if (all) return old ? pick(id).text : `SELECT id FROM jobs`;
  return `SELECT id FROM jobs WHERE ${filterFor(id)}`;
}

export async function returned(id: string, all: boolean, old: boolean) {
  await query(jobs(id, all, old));
  await query({ text: jobs(id, all, old), values: [] });
}
