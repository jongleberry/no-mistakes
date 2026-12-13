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
