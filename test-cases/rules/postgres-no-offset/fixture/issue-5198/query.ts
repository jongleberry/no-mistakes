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
  account: "accounts",
  entry: "entries",
  order: "orders",
  post: "posts",
  user: "users",
} as const;

export function wideProduct(
  left: "account" | "entry" | "order" | "post" | "user",
  right: "account" | "entry" | "order" | "post" | "user",
) {
  return read(`SELECT a.id FROM ${tables[left]} a JOIN ${tables[right]} b ON a.id = b.id`);
}
