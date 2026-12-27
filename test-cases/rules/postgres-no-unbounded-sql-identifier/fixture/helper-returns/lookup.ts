import { query } from "./db";
function column(name: string) {
  switch (name) {
    case "id": return "id";
    default: return "email";
  }
}
function identity(name: string) { return name; }
function label(name: string) { return `(lower('${name}'::text))`; }
export function lookup(name: string) {
  query(`SELECT ${column(name)} AS label`);
  query(`SELECT ${identity(name)} AS label`);
  query(`SELECT ${label(name)} AS label`);
}
