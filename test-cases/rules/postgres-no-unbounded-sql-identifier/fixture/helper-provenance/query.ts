import { query } from "./db";
function first(name: string, ...rest: string[]) { return name; }
async function identity(name: string) { return name; }
function accounts(key: string) {
  const names = { user: "users" };
  return names[key];
}
function projects(key: string) {
  const names = { org: "orgs" };
  return names[key];
}
export async function forwarded(name: string, options: string[], ready: boolean) {
  query(`SELECT id FROM ${first(name, ...options)}`);
  query(`SELECT id FROM ${await identity(name)}`);
  query(`SELECT id FROM ${identity(name)}`);
  query(`SELECT id FROM ${accounts(name)}`);
  query(`SELECT id FROM ${projects(name)}`);
  switch (name) {
    default:
      try { if (ready) break; return; } catch { return; }
  }
  const selected = process.env.TABLE;
  query(`SELECT id FROM ${selected}`);
}
export function recover(name: string) {
  switch (name) {
    default:
      try { throw name; } catch { break; }
  }
  const recovered = process.env.TABLE;
  query(`SELECT id FROM ${recovered}`);
}
