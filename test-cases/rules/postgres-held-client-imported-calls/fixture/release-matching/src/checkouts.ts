import { auditPool, pool } from "./db";

const client = await auditPool.connect();

async function finish() {
  client.release();
  await pool.query("select 1");
}

// #7224: the block-local `client` is a different binding from the module-level
// `client` that `finish` releases, so the release is not credited (finding).
export async function blockLocalUnresolved() {
  const audit = await auditPool.connect();
  {
    const client = await pool.connect();
    await finish();
    client.release();
  }
  audit.release();
}

// Control: a block-local checkout released before the query is not held.
export async function blockLocalReleased() {
  {
    const client = await pool.connect();
    client.release();
    await pool.query("select 2");
  }
}

// #6671: `finish` is declared next to the outer checkout, so calling it from a
// block that shadows `client` still releases the outer checkout (no finding).
export async function shadowCaller(other) {
  const client = await pool.connect();
  async function finishOuter() {
    client.release();
    await pool.query("select 3");
  }
  {
    const { client } = other;
    await finishOuter();
  }
}

// #6671 negative control: a helper declared inside the shadow releases the
// shadow, not the outer checkout, which stays held (finding).
export async function shadowedHelper(other) {
  const client = await pool.connect();
  {
    const { client } = other;
    async function finishShadow() {
      client.release();
      await pool.query("select 4");
    }
    await finishShadow();
  }
  client.release();
}

// #6671 loop head: the loop variable shadows `client` while the adjacent
// helper still releases the outer checkout (no finding).
export async function loopHead(others) {
  const client = await pool.connect();
  async function finishLoop() {
    client.release();
    await pool.query("select 5");
  }
  for (const client of others) {
    await finishLoop();
  }
}

// Control: no shadow, same declaration scope (no finding).
export async function plainHelper() {
  const client = await pool.connect();
  async function finishPlain() {
    client.release();
    await pool.query("select 6");
  }
  await finishPlain();
}

// Control: the helper never releases, so the checkout stays held (finding).
export async function leakyHelper() {
  const client = await pool.connect();
  async function queryOnly() {
    await pool.query("select 7");
  }
  await queryOnly();
  client.release();
}

// A hidden alias is a different binding from a same-named sibling declarator, so
// the helper's release of `audit` does not cover the held `client` (finding).
export async function hiddenAliasOtherBinding(other) {
  const client = await pool.connect(),
    audit = other;
  async function finishAudit() {
    audit.release();
    await pool.query("select 8");
  }
  {
    const audit = client;
    {
      const audit = null;
      await finishAudit();
    }
  }
}
