import { read } from "@example/db";
import sql from "sql-template-strings";

// Every `FOR UPDATE` here needs one unchanged value to pass and fail a test.
export async function negated(p: string | undefined) {
  const query = sql`SELECT id FROM negated`;
  if (p) {
    if (!p) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

export async function sequential(p: string | undefined) {
  const query = sql`SELECT id FROM sequential`;
  if (!p) query.append(sql` WHERE id IS NULL`);
  if (p) {
    query.append(!p ? sql` FOR UPDATE` : sql` ORDER BY id`);
  }
  await read(query);
}

export async function logical(p: string | undefined) {
  const query = sql`SELECT id FROM logical`;
  if (p) query.append((!p && sql` FOR UPDATE`) || sql` ORDER BY id`);
  await read(query);
}

export async function undefinedTwice(p: string | undefined) {
  const query = sql`SELECT id FROM undefined_twice`;
  if (p !== undefined) {
    if (undefined === p) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

export async function nullTwice(p: string | null) {
  const query = sql`SELECT id FROM null_twice`;
  if (p === null) {
    if (p !== null) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

export async function looseTwice(p: string | null | undefined) {
  const query = sql`SELECT id FROM loose_twice`;
  if (p != null) {
    if (p == undefined) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

export const destructured = async ({ p }: { p?: string }) => {
  const query = sql`SELECT id FROM destructured`;
  if (p) {
    if (!p) query.append(sql` FOR UPDATE`);
  }
  await read(query);
};

export async function copied(p: string | undefined) {
  const present = p !== undefined;
  const query = sql`SELECT id FROM copied`;
  if (present) {
    if (p === undefined) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

export async function constant(value: () => string | undefined) {
  const c = value();
  const query = sql`SELECT id FROM constant`;
  if (c !== undefined) {
    if (c === undefined) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

export async function wrapped(p?: string) {
  const query = sql`SELECT id FROM wrapped`;
  if (!!p) {
    if (!((p as string)! satisfies string)) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

export async function rest(...p: string[]) {
  const query = sql`SELECT id FROM rest`;
  if (p) {
    if (!p) query.append(sql` FOR UPDATE`);
  }
  await read(query);
}

export class Repo {
  method(p: boolean) {
    const query = sql`SELECT id FROM method`;
    if (p) {
      if (!p) query.append(sql` FOR UPDATE`);
    }
    return read(query);
  }
}
