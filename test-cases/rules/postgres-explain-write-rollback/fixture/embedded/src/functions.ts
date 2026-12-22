import { getClient, type PoolClient } from "@acme/db";
import { withRolledBackTransaction } from "@acme/db/testing";

async function cleanPlainFn() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 70");
  } finally {
    await client.query("ROLLBACK");
  }
}

async function unsafePlainFn() {
  const client = await getClient();
  await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 71");
}

export default async function cleanDefaultExport() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    await client.query("EXPLAIN ANALYZE UPDATE sample_jobs SET status = 'ok' WHERE id = 72");
  } finally {
    await client.query("ROLLBACK");
  }
}

export const cleanFnExpr = async function () {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 73");
  } finally {
    await client.query("ROLLBACK");
  }
};

export const unsafeFnExpr = async function () {
  const client = await getClient();
  await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 74");
};

export const cleanExprArrow = () =>
  withRolledBackTransaction((tx: PoolClient) =>
    tx.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 75"),
  );

export const unsafeExprArrow = async () => {
  const client = await getClient();
  return (() => client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 76"))();
};

class PlainRunner {
  async cleanMethod() {
    const client = await getClient();
    await client.query("BEGIN");
    try {
      await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 77");
    } finally {
      await client.query("ROLLBACK");
    }
  }

  async unsafeMethod() {
    const client = await getClient();
    await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 78");
  }
}

export class ExportedRunner {
  async cleanMethod() {
    const client = await getClient();
    await client.query("BEGIN");
    try {
      await client.query("EXPLAIN ANALYZE INSERT INTO sample_jobs (id) VALUES (79)");
    } finally {
      await client.query("ROLLBACK");
    }
  }

  async unsafeMethod() {
    const client = await getClient();
    await client.query("EXPLAIN ANALYZE INSERT INTO sample_jobs (id) VALUES (80)");
  }
}

export const objRunner = {
  async cleanMethod() {
    const client = await getClient();
    await client.query("BEGIN");
    try {
      await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 81");
    } finally {
      await client.query("ROLLBACK");
    }
  },
  async unsafeMethod() {
    const client = await getClient();
    await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 82");
  },
};

export async function cleanLabeled(flag: boolean) {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    outer: {
      if (flag) {
        break outer;
      }
      await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 83");
    }
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function unsafeLabeledCommit(flag: boolean) {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 84");
    outer: {
      if (flag) {
        await client.query("COMMIT");
        break outer;
      }
    }
  } finally {
    await client.query("ROLLBACK");
  }
}

const topClient = await getClient();
await topClient.query("BEGIN");
try {
  await topClient.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 85");
} finally {
  await topClient.query("ROLLBACK");
}
await topClient.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 86");

void cleanPlainFn;
void unsafePlainFn;
void PlainRunner;
