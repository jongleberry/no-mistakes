import { sql } from "@example/db";
const clauses = { lock: sql`FOR UPDATE` };
const config = {
  sibling: sql`FOR SHARE`,
  choice: enabled ? clauses : {},
  logical: enabled && clauses,
  inline: enabled ? { lock: sql`FOR UPDATE` } : {},
  plain: enabled ? 10 : 20,
};
export const CHOICE = config.choice;
export const LOGICAL = config.logical;
export const INLINE = config.inline;
export const PLAIN = config.plain;

const computed = { sibling: sql`FOR SHARE`, [key]: sql`FOR UPDATE`, size: 5 };
const grouped = { sibling: sql`FOR SHARE`, locks: [{ lock: sql`FOR UPDATE` }, { page: 3 }] };
export const COMPUTED = computed.lock;
export const SIZE = computed.size;
export const LOCKS = grouped.locks;
export const PAGE = grouped.locks["1"].page;

import { remote } from "./locks.mts";
const dynamic = {
  sibling: sql`FOR SHARE`,
  get lock() { return sql`FOR UPDATE`; },
  imported: remote,
  page: 7,
};
export const ACCESSOR = dynamic.lock;
export const REMOTE = dynamic.imported;
export const VALUE = dynamic.page;
