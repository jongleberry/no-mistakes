import { auditPool, pool } from "./db";

export async function releaseOnEitherBranch(flag: boolean, url: string) {
  const client = await pool.connect();

  async function finish() {
    function format() {
      return "done";
    }

    switch (flag) {
      case true:
        break;
    }
    repeat: for (const key in { a: 1 }) {
      if (key) continue repeat;
    }
    for (const key of ["a"]) {
      if (key) break;
    }
    for (let attempt = 0; attempt < 1; attempt++) {
      continue;
    }
    do {
      if (flag) break;
    } while (false);

    if (flag) {
      client.release();
    } else {
      client.release();
    }
    await fetch(url);
    return format();
  }

  return await finish();
}

export async function returnThroughCleanup(url: string) {
  const client = await pool.connect();

  async function finish() {
    try {
      return "done";
    } finally {
      client.release();
      await fetch(url);
    }
  }

  return await finish();
}

export async function catchAndExit(flag: boolean) {
  const client = await pool.connect();

  async function finish() {
    try {
      if (flag) throw "cancelled";
      await client.query("select 1");
    } catch {
      client.release();
      return;
    }
    client.release();
  }

  await finish();
}

export async function jumpThroughFinally() {
  const client = await pool.connect();
  done: {
    try {
      break done;
    } finally {
      client.release();
    }
  }
  return pool.query("select 1");
}

export async function finalizerOverridesReturn() {
  const client = await pool.connect();
  try {
    return "done";
  } finally {
    client.release();
    throw "cancelled";
  }
}

export async function catchAfterPureStatement() {
  const client = await pool.connect();
  try {
    ;
  } catch {
    client.release();
  }
  await client.query("select 1");
  client.release();
}

export async function replacedHelperLeavesCheckoutOpen(url: string) {
  const client = await pool.connect();
  function finish() {
    client.release();
  }
  finish = () => {};
  await finish();
  await fetch(url);
  client.release();
}

export async function queryInVarInitializer() {
  const client = await pool.connect();
  try {
    var result = await pool.query("select 1");
  } finally {
    client.release();
  }
  return result;
}

export async function checkoutCarriesIntoNextJob(jobs: string[], cancelled: boolean) {
  const audit = await auditPool.connect();
  const clients = [];
  for (const job of jobs) {
    if (cancelled) {
      audit.release();
      return;
    }
    await pool.query("select id from jobs where id = $1", [job]);
    const client = await pool.connect();
    clients.push(client);
  }
  for (const client of clients) client.release();
  audit.release();
}
