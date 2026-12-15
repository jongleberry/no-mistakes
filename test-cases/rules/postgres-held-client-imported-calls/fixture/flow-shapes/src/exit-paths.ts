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

export async function replayInitializedGuard() {
  try {
    let client;
    for (;;) {
      if (client) {
        client.release();
        break;
      }
      client = await pool.connect();
    }
  } catch {
    await pool.query("select 2");
  }
}

export async function replayThrowingGuard(more) {
  try {
    let client;
    for (;;) {
      if (client && more()) {
        client.release();
        break;
      }
      client = await pool.connect();
    }
  } catch {
    await pool.query("select 3");
  }
}

export async function explicitNullBreak(stop) {
  let client;
  for (;;) {
    if (client != null) break;
    client = await pool.connect();
    if (stop) break;
  }
  client.release();
  await pool.query("select 4");
}

export async function reversedUndefinedBreak(stop) {
  let client;
  for (;;) {
    if (undefined !== client) break;
    client = await pool.connect();
    if (stop) break;
  }
  client.release();
  await pool.query("select 5");
}

export async function shadowedNullGuard() {
  const client = await pool.connect();
  {
    let client;
    for (;;) {
      if (client != null) break;
      client = await pool.connect();
    }
    client.release();
  }
  await pool.query("select 6");
  client.release();
}

export async function switchCaseShadowCatch(mode) {
  const client = await pool.connect();
  switch (mode) {
    case "setup":
      let client = null;
      break;
    default:
      try {
        if (client) {
        }
      } catch {
        await pool.query("select 7");
      }
  }
  client.release();
}

export async function eagerClassBeforeRelease(disabled) {
  const client = await pool.connect();
  try {
    class Mode {
      static {
        if (disabled) throw new Error("disabled");
      }
    }
    if (Mode) client.release();
  } finally {
    await pool.query("select 8");
  }
}

export async function destructuredCatchBeforeRelease(cancelled) {
  const client = await pool.connect();
  try {
    if (cancelled) throw null;
    client.release();
  } catch ({ message }) {
    client.release();
  } finally {
    await pool.query("select 9");
  }
}

export async function switchDiscriminantHelper(url: string) {
  const client = await pool.connect();
  async function finish() {
    client.release();
    await fetch(url);
    return "done";
  }
  switch (await finish()) {
    case "done":
      let client = null;
      break;
  }
}
