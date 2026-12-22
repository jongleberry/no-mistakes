import { getClient } from "@acme/db";

const JOB_IDS = [50, 51] as const;

export async function cleanForOfSelfContainedTx() {
  const client = await getClient();
  for (const id of JOB_IDS) {
    await client.query("BEGIN");
    try {
      await client.query(`EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = ${id}`);
    } finally {
      await client.query("ROLLBACK");
    }
  }
}

export async function cleanForOfOuterTx() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    for (const id of JOB_IDS) {
      await client.query(`EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = ${id}`);
    }
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function cleanForOfBreakContinue() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    for (const id of JOB_IDS) {
      if (id === 50) {
        continue;
      }
      await client.query(`EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = ${id}`);
      if (id === 51) {
        break;
      }
    }
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function cleanClassicForOuterTx() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    for (let i = 0; i < 2; i++) {
      await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 52");
    }
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function cleanForInOuterTx(record: Record<string, number>) {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    for (const key in record) {
      void key;
      await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 53");
    }
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function cleanWhileOuterTx(hasMore: boolean) {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    while (hasMore) {
      await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 54");
      break;
    }
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function cleanDoWhileOuterTx(hasMore: boolean) {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    do {
      await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 55");
    } while (hasMore);
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function cleanSwitchOuterTx(mode: string) {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    switch (mode) {
      case "a":
        await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 56");
        break;
      default:
        await client.query("EXPLAIN ANALYZE UPDATE sample_jobs SET status = 'ready' WHERE id = 57");
        break;
    }
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function unsafeLoopNoTx() {
  const client = await getClient();
  for (const id of JOB_IDS) {
    await client.query(`EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = ${id}`);
  }
}

export async function unsafeCommitInLoop() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    for (const id of JOB_IDS) {
      await client.query(`EXPLAIN ANALYZE UPDATE sample_jobs SET status = 'ready' WHERE id = ${id}`);
      await client.query("COMMIT");
    }
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function unsafeRollbackOnlyInLoop() {
  const client = await getClient();
  await client.query("BEGIN");
  for (const id of JOB_IDS) {
    await client.query(`EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = ${id}`);
    await client.query("ROLLBACK");
  }
}

export async function unsafeSwitchNoTx(mode: string) {
  const client = await getClient();
  switch (mode) {
    case "a":
      await client.query("EXPLAIN ANALYZE INSERT INTO sample_jobs (id) VALUES (58)");
      break;
    default:
      break;
  }
}

export async function unsafeSwitchWithCommit(mode: string) {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    switch (mode) {
      case "a":
        await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 59");
        await client.query("COMMIT");
        break;
      default:
        break;
    }
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function unsafeReassignInLoop() {
  let client = await getClient();
  await client.query("BEGIN");
  try {
    for (const id of JOB_IDS) {
      await client.query(`EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = ${id}`);
      client = await getClient();
    }
  } finally {
    await client.query("ROLLBACK");
  }
}
