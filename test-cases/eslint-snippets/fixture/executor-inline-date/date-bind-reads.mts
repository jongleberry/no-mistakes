import type { SessionExecutor } from "./db.mjs";
import sql from "./sql.mjs";

type Widget = { id: string };

async function writeDate(id: string, at: Date, query: SessionExecutor) {
  await query(sql`UPDATE widgets SET seen_at = ${at} WHERE id = ${id}`);
}

export async function repeatedDateBind(query: SessionExecutor, at: Date) {
  const { rows } = await query<Widget>(
    sql`SELECT id FROM widgets WHERE opened_at <= ${at} AND closed_at >= ${at as Date}`,
  );
  const row = rows[0];
  if (!row) return;
  return writeDate(row.id, at, query);
}

export async function untrustedTagEscape(
  query: SessionExecutor,
  at: Date,
  tag: (strings: TemplateStringsArray, ...values: unknown[]) => unknown,
) {
  const { rows } = await query<Widget>(sql`SELECT id FROM widgets`);
  const row = rows[0];
  if (!row) return;
  tag`seen at ${at}`;
  return writeDate(row.id, at, query);
}

export async function nullGuardedDate(query: SessionExecutor, at: Date | null) {
  if (at === null) return;
  const { rows } = await query<Widget>(sql`SELECT id FROM widgets`);
  const row = rows[0];
  if (!row) return;
  return writeDate(row.id, at, query);
}

export async function truthinessGuardedDate(query: SessionExecutor, at: Date | null) {
  const { rows } = await query<Widget>(sql`SELECT id FROM widgets`);
  const row = rows[0];
  if (!row) return;
  if (at) return writeDate(row.id, at, query);
}

export async function conditionalGuardedDate(query: SessionExecutor, at: Date | null) {
  const { rows } = await query<Widget>(sql`SELECT id FROM widgets`);
  const row = rows[0];
  if (!row) return;
  return at ? writeDate(row.id, at, query) : undefined;
}

export async function logicalGuardedDate(query: SessionExecutor, at: Date | null) {
  const { rows } = await query<Widget>(sql`SELECT id FROM widgets`);
  const row = rows[0];
  if (at && row !== undefined) return writeDate(row.id, at, query);
}

export async function reversedNullishGuard(query: SessionExecutor, at: Date | null | undefined) {
  if (null === at || undefined === at) return;
  const { rows } = await query<Widget>(sql`SELECT id FROM widgets`);
  const row = rows[0];
  if (!row) return;
  return writeDate(row.id, at, query);
}

export async function conditionalEscape(
  query: SessionExecutor,
  at: Date,
  enabled: boolean,
  consume: (value: Date | null) => void,
) {
  const { rows } = await query<Widget>(sql`SELECT id FROM widgets`);
  const row = rows[0];
  if (!row) return;
  consume(enabled ? at : null);
  return writeDate(row.id, at, query);
}

export async function shadowedUndefined(query: SessionExecutor, at: Date, undefined: unknown) {
  if (undefined == at) return;
  const { rows } = await query<Widget>(sql`SELECT id FROM widgets`);
  const row = rows[0];
  if (!row) return;
  return writeDate(row.id, at, query);
}

export async function trustedDateFragment(query: SessionExecutor, at: Date) {
  const fragment = sql`${at}`;
  const { rows } = await query<Widget>(sql`SELECT id FROM widgets WHERE opened_at <= ${fragment}`);
  const row = rows[0];
  if (!row) return;
  return writeDate(row.id, at, query);
}

async function writeHeadlessQuery(id: string, at: Date, query: SessionExecutor) {
  await query(sql`${at} WHERE id = ${id}`);
}

export async function headlessQuery(query: SessionExecutor, at: Date) {
  const { rows } = await query<Widget>(sql`SELECT id FROM widgets`);
  const row = rows[0];
  if (!row) return;
  return writeHeadlessQuery(row.id, at, query);
}
