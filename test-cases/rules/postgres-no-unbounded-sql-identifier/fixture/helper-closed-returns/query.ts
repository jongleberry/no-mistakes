import { query } from "./db";
const USERS = "users";
const tables = { user: "users", org: "orgs" };
const changed = { user: "users" };
changed.user = process.env.TABLE;
async function table(kind: string) {
  switch (kind) {
    case "user": return "users";
    default: return "orgs";
  }
}
function fixed() { return USERS; }
function byKey(key: string) { return tables[key]; }
function mutated(key: string) { return changed[key]; }
function unreadable(record: Record<string, string>, key: string) { return record[key]; }
export async function read(kind: string, data: Record<string, string>) {
  query(`SELECT id FROM ${await table(kind)}`);
  query(`SELECT id FROM ${fixed()}`);
  query(`SELECT id FROM ${byKey(kind)}`);
  query(`SELECT id FROM ${mutated(kind)}`);
  query(`SELECT id FROM ${unreadable(data, kind)}`);
  query(`SELECT id FROM ${table(kind)}`);
}
