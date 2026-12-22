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

export async function unsafeWriteBeforeCommitInForOf() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 60");
    for (const _id of JOB_IDS) {
      await client.query("COMMIT");
    }
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function unsafeWriteBeforeCommitInFor() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 61");
    for (let i = 0; i < JOB_IDS.length; i++) {
      await client.query("COMMIT");
    }
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function unsafeWriteBeforeCommitInForIn() {
  const client = await getClient();
  const obj: Record<string, number> = { a: 1 };
  await client.query("BEGIN");
  try {
    await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 62");
    for (const _k in obj) {
      await client.query("COMMIT");
    }
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function unsafeWriteBeforeCommitInWhile(flag: boolean) {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 63");
    while (flag) {
      await client.query("COMMIT");
    }
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function unsafeWriteBeforeCommitInDoWhile() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 64");
    do {
      await client.query("COMMIT");
    } while (false);
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function unsafeWriteBeforeCommitInSwitch(mode: string) {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 65");
    switch (mode) {
      case "a":
        await client.query("COMMIT");
        break;
      default:
        break;
    }
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function unsafeBreakSkipsRollback(flag: boolean) {
  const client = await getClient();
  for (const id of JOB_IDS) {
    await client.query("BEGIN");
    await client.query(`EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = ${id}`);
    if (flag) {
      break;
    }
    await client.query("ROLLBACK");
  }
}

export async function unsafeContinueSkipsRollback(flag: boolean) {
  const client = await getClient();
  for (const id of JOB_IDS) {
    await client.query("BEGIN");
    await client.query(`EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = ${id}`);
    if (flag) {
      continue;
    }
    await client.query("ROLLBACK");
  }
}

export async function unsafeCommitInLoopHeader() {
  const client = await getClient();
  await client.query("BEGIN");
  try {
    await client.query("EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = 66");
    for (let i = 0; i < 1; await client.query("COMMIT"), i++) {
      void i;
    }
  } finally {
    await client.query("ROLLBACK");
  }
}

export async function cleanBreakOuterWithFinally(flag: boolean) {
  const client = await getClient();
  outer: for (const id of JOB_IDS) {
    await client.query("BEGIN");
    try {
      for (const _inner of JOB_IDS) {
        await client.query(`EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = ${id}`);
        if (flag) {
          break outer;
        }
      }
    } finally {
      await client.query("ROLLBACK");
    }
  }
}

export async function unsafeBreakOuterSkipsRollback(flag: boolean) {
  const client = await getClient();
  outer: for (const id of JOB_IDS) {
    await client.query("BEGIN");
    for (const _inner of JOB_IDS) {
      await client.query(`EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = ${id}`);
      if (flag) {
        break outer;
      }
    }
    await client.query("ROLLBACK");
  }
}

export async function cleanContinueOuterWithFinally(flag: boolean) {
  const client = await getClient();
  outer: for (const id of JOB_IDS) {
    await client.query("BEGIN");
    try {
      for (const _inner of JOB_IDS) {
        await client.query(`EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = ${id}`);
        if (flag) {
          continue outer;
        }
      }
    } finally {
      await client.query("ROLLBACK");
    }
  }
}

export async function unsafeContinueOuterSkipsRollback(flag: boolean) {
  const client = await getClient();
  outer: for (const id of JOB_IDS) {
    await client.query("BEGIN");
    for (const _inner of JOB_IDS) {
      await client.query(`EXPLAIN ANALYZE DELETE FROM sample_jobs WHERE id = ${id}`);
      if (flag) {
        continue outer;
      }
    }
    await client.query("ROLLBACK");
  }
}
