import { getClient } from "@acme/db";

class Wrapper {
  constructor(public value: unknown) {}
}

function tag(_strings: TemplateStringsArray, ..._values: unknown[]) {}
function collect(..._items: unknown[]) {}

export async function cleanComputedMember() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    const plan = (await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 100"))
      .rows[0];
    void plan;
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function unsafeComputedMember() {
  const client = await getClient();
  const plan = (await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 101"))
    .rows[0];
  void plan;
}

export async function cleanConditional(flag: boolean) {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    const res = flag
      ? await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 102")
      : null;
    void res;
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function unsafeConditional(flag: boolean) {
  const client = await getClient();
  const res = flag
    ? await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 103")
    : null;
  void res;
}

export async function cleanLogical(flag: boolean) {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    flag && (await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 104"));
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function unsafeLogical(flag: boolean) {
  const client = await getClient();
  flag && (await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 105"));
}

export async function cleanOptionalChain() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    const first = (await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 106"))
      ?.rows[0];
    void first;
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function unsafeOptionalChain() {
  const client = await getClient();
  const first = (await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 107"))
    ?.rows[0];
  void first;
}

export async function cleanUnary() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    void (await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 108"));
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function unsafeUnary() {
  const client = await getClient();
  void (await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 109"));
}

export async function cleanNew() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    new Wrapper(await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 110"));
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function unsafeNew() {
  const client = await getClient();
  new Wrapper(await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 111"));
}

export async function* cleanYield() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    yield await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 112");
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function* unsafeYield() {
  const client = await getClient();
  yield await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 113");
}

export async function cleanTaggedTemplate() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    tag`${await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 114")}`;
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function unsafeTaggedTemplate() {
  const client = await getClient();
  tag`${await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 115")}`;
}

export async function cleanSpreadArg() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    collect(...(await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 116")).rows);
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function unsafeSpreadArg() {
  const client = await getClient();
  collect(...(await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 117")).rows);
}
