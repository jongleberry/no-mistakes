import { query, sql } from "@example/db";
import { helper } from "./helpers.mts";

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
