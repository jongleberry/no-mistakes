import { query } from "@example/db";
import { filterFor } from "@example/sql";

// Each choice is passed plainly, in an object, in a `const` and in a `const` object.
// `wrapped-advised.mts` has the twins of these cases.
export async function choice(id: string, remove: boolean) {
  await query(remove ? `SELECT ${filterFor(id)}` : `DELETE FROM jobs WHERE ${filterFor(id)}`);
  await query({ text: remove ? `SELECT ${filterFor(id)}` : `DELETE FROM jobs WHERE ${filterFor(id)}`, values: [] });
  const text = remove ? `SELECT ${filterFor(id)}` : `DELETE FROM jobs WHERE ${filterFor(id)}`;
  await query(text);
  await query({ text, values: [] });
  const request = { text: remove ? `SELECT ${filterFor(id)}` : `DELETE FROM jobs WHERE ${filterFor(id)}`, values: [] };
  await query(request);
}

const TEXTS = { all: `SELECT id FROM jobs`, old: `SELECT id FROM old_jobs` } as const;

function choiceOrText(id: string, all: boolean, old: boolean) {
  if (all) return old ? `SELECT id FROM old_jobs` : `SELECT id FROM jobs`;
  return `SELECT id FROM jobs WHERE ${filterFor(id)}`;
}

function trimmedOrText(id: string, all: boolean) {
  if (all) return `SELECT id FROM jobs`.trim();
  return `SELECT id FROM jobs WHERE ${filterFor(id)}`;
}

function memberOrText(id: string, all: boolean) {
  if (all) return TEXTS.all;
  return `SELECT id FROM jobs WHERE ${filterFor(id)}`;
}

export async function returned(id: string, all: boolean, old: boolean) {
  await query(choiceOrText(id, all, old));
  await query({ text: choiceOrText(id, all, old), values: [] });
  await query(trimmedOrText(id, all));
  await query(memberOrText(id, all));
}
