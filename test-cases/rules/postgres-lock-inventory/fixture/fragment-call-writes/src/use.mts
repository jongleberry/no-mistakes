import { query, sql } from "@example/db";
import { helper } from "./helpers.mts";
import { observe } from "@example/opaque";

function replace(options) { options.lock = sql`FOR UPDATE`; }
function inspect(options) { return options.page; }

export async function assigned() {
  const config = { strict: sql`FOR SHARE`, lock: 1 };
  Object.assign(config, { lock: sql`FOR UPDATE` });
  await query(helper(config.lock)); // GAP
}

export async function localWrite() {
  const config = { strict: sql`FOR SHARE`, lock: 1 };
  replace(config);
  await query(helper(config.lock)); // GAP
}

export async function aliasedWrite() {
  const config = { strict: sql`FOR SHARE`, lock: 1 };
  const alias = config;
  replace(alias);
  await query(helper(config.lock)); // GAP
}

export async function nestedWrite() {
  const config = { strict: sql`FOR SHARE`, nested: { inner: { lock: 1 } } };
  Object.assign(config, { nested: { inner: { lock: sql`FOR UPDATE` } } });
  await query(helper(config.nested.inner.lock)); // GAP
}

export async function plainSibling() {
  const config = { strict: sql`FOR SHARE`, page: 1 };
  inspect(config);
  await query(helper(config.page)); // CLEAN
}

export async function nestedArgument() {
  const config = { strict: sql`FOR SHARE`, nested: { inner: { lock: 1 } } };
  replace(config.nested.inner);
  await query(helper(config.nested.inner.lock)); // GAP
}

export async function plainRead() {
  const config = { strict: sql`FOR SHARE`, page: 1 };
  const page = config.page;
  await query(helper(config.page)); // CLEAN
}

export async function loopLocal() {
  const config = { strict: sql`FOR SHARE`, lock: 1 };
  const alias = config;
  for (let i = 0; i < 2; i++) {
    await query(helper(config.lock)); // GAP
    replace(alias);
  }
}

export async function loopMember(items) {
  const config = { strict: sql`FOR SHARE`, lock: 1 };
  for (const item of items) {
    await query(helper(config.lock)); // GAP
    Object.assign(config, { lock: sql`FOR UPDATE` });
  }
}

function Writer(options) { options.lock = sql`FOR UPDATE`; }
export async function loopConstructor(n) {
  const config = { strict: sql`FOR SHARE`, lock: 1 };
  while (n-- > 0) {
    await query(helper(config.lock)); // GAP
    new Writer(config);
  }
}

function writeTag(strings, options) { options.lock = sql`FOR UPDATE`; }
export async function loopTag(n) {
  const config = { strict: sql`FOR SHARE`, lock: 1 };
  do {
    await query(helper(config.lock)); // GAP
    writeTag`${config}`;
  } while (--n > 0);
}

export async function fresh(ids) {
  for (const id of ids) {
    const config = { order: sql`FOR UPDATE`, page: 1 };
    await query(helper(config.page)); // CLEAN
    replace(config);
  }
}

export async function nested(ids, n) {
  for (const id of ids) {
    const config = { order: sql`FOR UPDATE`, lock: 1 };
    await query(helper(config.lock)); // CLEAN
    for (let i = 0; i < n; i++) {
      const alias = config;
      await query(helper(config.lock)); // GAP
      replace(alias);
    }
  }
}

export async function shared(n) {
  const outside = { order: sql`FOR UPDATE`, lock: 1 };
  while (n-- > 0) {
    const alias = outside;
    await query(helper(alias.lock)); // GAP
    replace(alias);
  }
}

export async function hoisted(n) {
  do {
    var config = { order: sql`FOR UPDATE`, lock: 1 };
    await query(helper(config.lock)); // GAP
    replace(config);
  } while (--n > 0);
}

export async function initiallyPlain() {
  const config = { lock: 1 };
  replace(config);
  await query(helper(config.lock)); // GAP
}

export async function ordinary(req) {
  console.log(req);
  await query(helper(req.params.id)); // CLEAN
}

export async function opaque() {
  const config = { lock: 1 };
  observe(config);
  await query(helper(config.lock)); // CLEAN
}

const setSecond = (other, options) => { options.lock = sql`FOR SHARE`; };
export async function propertyAndArgument() {
  const config = { lock: 1, page: 1 };
  const other = { lock: 1 };
  const alias = config;
  await query(helper(config.lock)); // CLEAN
  setSecond(other, alias);
  await query(helper(config.lock)); // GAP
  await query(helper(config.page)); // CLEAN
  await query(helper(other.lock)); // CLEAN
}

const setPage = function (options) { options.page = 2; };
export async function scalarWrite() {
  const config = { page: 1 };
  setPage(config);
  await query(helper(config.page)); // CLEAN
}

export async function classic(n) {
  for (const config = { order: sql`FOR UPDATE`, lock: 1 }; n > 0; n--) {
    await query(helper(config.lock)); // GAP
    replace(config);
  }
  for (let config = { lock: 1 }; n < 5; n++) {
    await query(helper(config.lock)); // GAP
    replace(config);
  }
  for (let i = 0; i < n; i++) {
    const config = { lock: 1 };
    await query(helper(config.lock)); // CLEAN
    replace(config);
  }
}

export async function heads(items) {
  for (const item of [{ lock: 1 }, { lock: 2 }]) {
    await query(helper(item.lock)); // CLEAN
    replace(item);
  }
  for (const key in items) {
    await query(helper(key.length)); // CLEAN
    setLength(key);
  }
}
function setLength(options) { if (typeof options === "object") options.length = sql`FOR UPDATE`; }

export async function identity() {
  const inner = { lock: 1 };
  const outer = { inner, lock: 1 };
  const alias = inner;
  replace(alias);
  await query(helper(outer.lock)); // CLEAN
  await query(helper(inner.lock)); // GAP
  await query(helper(outer.inner.lock)); // GAP

  const base = { lock: 1 };
  const copy = { ...base };
  replace(copy);
  await query(helper(base.lock)); // CLEAN
  await query(helper(copy.lock)); // GAP
}

function set(options, value) { options.lock = value; }
export async function inputs() {
  const config = { lock: 1 };
  set(config, 2);
  await query(helper(config.lock)); // CLEAN
}
