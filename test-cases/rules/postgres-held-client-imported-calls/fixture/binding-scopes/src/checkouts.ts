import { pool } from "./db";

export async function object(other) {
  const client = await pool.connect();
  {
    const { client } = other;
    client.release();
  }
  await pool.query("select 1");
  client.release();
  await pool.query("select 2");
}

export async function nested(other) {
  const client = await pool.connect();
  {
    const [{ item: [client] }] = other;
    client.release();
    await pool.query("select 3");
  }
  client.release();
}

export async function loop(others, skip) {
  const client = await pool.connect();
  for (const client of others) {
    client.release();
    await pool.query("select 4");
    if (skip) continue;
    break;
  }
  await pool.query("select 5");
  client.release();
  await pool.query("select 6");
}

export async function checkedOut() {
  {
    var client = await pool.connect();
  }
  await pool.query("select 7");
  client.release();
  await pool.query("select 8");
}

export async function released(url) {
  const client = await pool.connect();
  {
    var alias = client;
  }
  alias.release();
  await fetch(url);
}

export async function changed(other) {
  const client = await pool.connect();
  var alias = client;
  alias = other;
  alias.release();
  await pool.query("select 9");
  client.release();
}

export async function heads(other, keys) {
  const client = await pool.connect();
  for (let client = other; client; client = null) {
    client.release();
    await pool.query("select 10");
  }
  for (const client in keys) {
    await pool.query("select 11");
  }
  client.release();
}

export async function branch(other, replace) {
  const client = await pool.connect();
  var alias = client;
  if (replace) alias = other;
  alias.release();
  await pool.query("select 12");
  client.release();
}

export async function loopAlias() {
  const client = await pool.connect();
  const saved = client;
  for (let client = saved; client; client = null) {
    client.release();
    await pool.query("select 13");
  }
}

export async function iteration(others) {
  const client = await pool.connect();
  var current = client;
  for (var current of others) {
    current.release();
    await pool.query("select 14");
  }
  client.release();
}

export async function assigned(others) {
  const client = await pool.connect();
  let alias = client;
  for (alias of others) {
    alias.release();
    await pool.query("select 15");
  }
  client.release();
}

export async function updates(more) {
  for (const client = await pool.connect(); more(); await pool.query("select 16")) {
    await client.query("select 17");
  }
}

export async function releasedUpdate(more) {
  for (const client = await pool.connect(); more(); await pool.query("select 18")) {
    client.release();
    continue;
  }
}

export async function testThrows(more) {
  try {
    for (const client = await pool.connect(); more();) {
      client.release();
      break;
    }
  } catch {
    await pool.query("select 19");
  }
}

export async function testless() {
  for (const client = await pool.connect();;) {
    client.release();
    break;
  }
  await pool.query("select 20");
}

export async function laterBreak() {
  let client;
  for (;;) {
    if (client) break;
    client = await pool.connect();
  }
  await pool.query("select 21");
  client.release();
  await pool.query("select 22");
}

export async function laterLabeledBreak() {
  let client;
  outer: for (;;) {
    if (client) break outer;
    client = await pool.connect();
    continue outer;
  }
  await pool.query("select 23");
  client.release();
}

export async function shadows(other) {
  const client = await pool.connect();
  var alias = client;
  {
    class alias { static release() {} }
    alias.release();
  }
  await pool.query("select 24");
  try {
    throw other;
  } catch (alias) {
    alias.release();
    await pool.query("select 25");
  }
  alias.release();
}

export async function loopWrites(other, condition) {
  const client = await pool.connect();
  var alias = client;
  for (alias = other; condition;) {
    alias.release();
    await pool.query("select 26");
    break;
  }
  client.release();
}

export async function updateWrite(other, condition) {
  const client = await pool.connect();
  var alias = client;
  for (let i = 0; i < 2; i++, alias = other) {
    if (condition(i)) continue;
    alias.release();
    await pool.query("select 27");
  }
  client.release();
}

export async function patterns(rows) {
  const client = await pool.connect();
  var alias = client;
  for ([alias] of rows) {
    alias.release();
    await pool.query("select 28");
    break;
  }
  client.release();
}

export async function lazy(done) {
  let client;
  for (;;) {
    if (!client) client = await pool.connect();
    if (done()) break;
  }
  client.release();
  await pool.query("select 29");
}

export async function declaredPattern(other) {
  const client = await pool.connect();
  var alias = client;
  var { alias } = other;
  alias.release();
  await pool.query("select 30");
  client.release();
}

export async function assignedPattern(others) {
  const client = await pool.connect();
  var alias = client;
  [alias] = others;
  alias.release();
  await pool.query("select 31");
  client.release();
}

export async function redeclared() {
  const client = await pool.connect();
  var alias = client;
  var alias;
  alias.release();
  await pool.query("select 32");
}

export async function declaredLiteral() {
  const client = await pool.connect();
  const [alias] = [client];
  alias.release();
  await pool.query("select 33");
}

export async function assignedLiteral() {
  const client = await pool.connect();
  let alias;
  [alias] = [client];
  alias.release();
  await pool.query("select 34");
}

export async function replacementLiteral(replacement) {
  const client = await pool.connect();
  const [alias] = [replacement];
  alias.release();
  await pool.query("select 35");
  client.release();
}

export async function reorderedSources() {
  const client = await pool.connect();
  let alias = null;
  let copy;
  [alias, copy] = [client, alias];
  copy.release();
  await pool.query("select 36");
  client.release();
}

export async function uncertainDefault(maybe) {
  const client = await pool.connect();
  const [alias = client] = [maybe];
  alias.release();
  await pool.query("select 37");
  client.release();
}

export async function defaultFallback() {
  const client = await pool.connect();
  const [alias = client] = [];
  alias.release();
  await pool.query("select 38");
}

export async function nestedLiteral() {
  const client = await pool.connect();
  const [[alias]] = [[client]];
  alias.release();
  await pool.query("select 39");
}

export async function nestedReplacement() {
  const client = await pool.connect();
  const [[alias]] = [[[client]]];
  alias.release();
  await pool.query("select 40");
  client.release();
}

export async function spreadPrefix(others) {
  const client = await pool.connect();
  const [alias, ...rest] = [client, ...others];
  alias.release();
  await pool.query("select 41");
}

export async function spreadUnknown(others) {
  const client = await pool.connect();
  const [alias] = [...others];
  alias.release();
  await pool.query("select 42");
  client.release();
}

export async function spreadAfterHole(others) {
  const client = await pool.connect();
  let alias;
  [, alias] = [undefined, ...others];
  alias.release();
  await pool.query("select 43");
  client.release();
}

export async function destructuredCheckoutQuery() {
  const [client, rows] = [await pool.connect(), await pool.query("select 44")];
  client.release();
  return rows;
}

export async function assignedDestructuredCheckoutQuery() {
  let client;
  let rows;
  [client, rows] = [await pool.connect(), await pool.query("select 45")];
  client.release();
  return rows;
}

export async function queryBeforeDestructuredCheckout() {
  const [rows, client] = [await pool.query("select 46"), await pool.connect()];
  client.release();
  return rows;
}
