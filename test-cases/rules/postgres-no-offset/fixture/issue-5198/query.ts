import { query as read } from "@example/db";

const config = {
  user: { table: "users", column: "user_id" },
  post: { table: "posts", column: "post_id" },
} as const;

export function byKind(kind: "user" | "post") {
  const entry = config[kind];
  return read(`SELECT ${entry.column} FROM ${entry.table} WHERE id = $1`, [1]);
}

export function openKey(kind: string) {
  const open = {
    user: { table: "users", column: "user_id" },
    post: { table: "posts", column: "post_id" },
  } as const;
  const entry = open[kind];
  return read(`SELECT ${entry.column} FROM ${entry.table} WHERE id = $1`, [1]);
}

export function nonliteralValue(kind: "user" | "post", column: string) {
  const mixed = {
    user: { table: "users", column },
    post: { table: "posts", column: "post_id" },
  } as const;
  const entry = mixed[kind];
  return read(`SELECT ${entry.column} FROM ${entry.table} WHERE id = $1`, [1]);
}

const mutable = {
  user: { table: "users", column: "user_id" },
  post: { table: "posts", column: "post_id" },
} as const;

export function mutate(kind: "user" | "post", column: string) {
  const entry = mutable[kind];
  Object.assign(entry, { column });
  return read(`SELECT ${entry.column} FROM ${entry.table} WHERE id = $1`, [1]);
}

const literalTemplates = {
  user: { table: `users`, column: `user_id` },
  post: { table: `posts`, column: `post_id` },
} as const;

export function templateValues(kind: "user" | "post") {
  const entry = literalTemplates[kind];
  return read(`SELECT ${entry.column} FROM ${entry.table} WHERE id = $1`, [1]);
}

const tables = {
  live: {
    account: "accounts",
    entry: "entries",
    order: "orders",
    post: "posts",
    user: "users",
    invoice: "invoices",
  },
  audit: {
    account: "account_audit",
    entry: "entry_audit",
    order: "order_audit",
    post: "post_audit",
    user: "user_audit",
    invoice: "invoice_audit",
  },
  archive: {
    account: "archived_accounts",
    entry: "archived_entries",
    order: "archived_orders",
    post: "archived_posts",
    user: "archived_users",
    invoice: "archived_invoices",
  },
} as const;

export function wideLookup(
  group: "live" | "audit" | "archive",
  kind: "account" | "entry" | "order" | "post" | "user" | "invoice",
) {
  const groupTables = tables[group];
  return read(`SELECT id FROM ${groupTables[kind]}`);
}
