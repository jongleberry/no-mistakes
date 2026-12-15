import { pool } from "./db";

export async function repeatedTestQuery() {
  let client: any;
  for (; (await pool.query("select 'repeated-test'")).rowCount; client = await pool.connect()) {
    if (client) {
      client.release();
      break;
    }
  }
}

export async function testAssignmentRebindsAlias(other: any) {
  const client = await pool.connect();
  var alias = client;
  for (; (alias = other);) {
    alias.release();
    await pool.query("select 'test-assignment'");
    break;
  }
  client.release();
}

export async function updateReleaseBeforeQuery() {
  for (const client = await pool.connect(); more(); (client.release(), await pool.query("select 'update-release'"))) {
  }
}

export async function initSequenceThrow() {
  let client: any;
  try {
    for (client = await pool.connect(), validate();;) {
      client.release();
      break;
    }
  } catch {
    await pool.query("select 'init-sequence-throw'");
  }
}

export async function updateSequenceThrow() {
  let client: any;
  try {
    for (let i = 0; i < 2; (client = await pool.connect(), validate())) {
      i += 1;
      continue;
    }
  } catch {
    await pool.query("select 'update-sequence-throw'");
  }
}

export async function multipleDeclaratorThrow() {
  try {
    for (const client = await pool.connect(), unused = fail();;) {
      client.release();
      break;
    }
  } catch {
    await pool.query("select 'multiple-declarator-throw'");
  }
}

export async function breakSkipsUpdate() {
  let client: any;
  try {
    for (let i = 0; i < 2; (client = await pool.connect(), validate())) {
      break;
    }
  } catch {
    await pool.query("select 'break-skips-update'");
  }
}
