import { query } from "@example/db";
import { filterFor, itemsFor } from "@example/sql";

// `advised.mts` has the twin of each case.
export async function writtenStarts(id: string) {
  await query(`UPDATE jobs SET state = 'old' WHERE ${filterFor(id)}`);
  await query(`DELETE FROM jobs WHERE ${filterFor(id)}`);
  await query(`INSERT INTO jobs (id) SELECT id FROM drafts WHERE ${filterFor(id)}`);
  await query(`WITH ${itemsFor(id)} SELECT id FROM jobs`);
  await query(`/* listJobs */ SELECT id FROM jobs WHERE ${filterFor(id)}`);
}

export async function storedChoice(id: string, remove: boolean) {
  const statement = remove
    ? `DELETE FROM jobs WHERE ${id}`
    : `UPDATE jobs SET state = 'old' WHERE ${id}`;
  await query(statement);
}

export async function trimmed(id: string) {
  await query(`
    SELECT id FROM jobs WHERE ${filterFor(id)}
  `.trim());
}

export async function joined(id: string, limit: string) {
  const text = ["SELECT id FROM jobs", filterFor(id), limit].filter(Boolean).join(" ");
  await query(text);
  await query([`DELETE FROM jobs`, filterFor(id)].join("\n"));
}
