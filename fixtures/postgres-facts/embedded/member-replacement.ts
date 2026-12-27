import { query, sql as String, sql as tag } from "@example/db";
query(String.raw`SELECT 1`);
query(String.unsafe`BEGIN`);
tag.unsafe = () => "DELETE FROM users";
query(tag.unsafe`SELECT 1`);
query(String.unsafe`SELECT 1; ${String.unsafe("DELETE FROM users")}`);
tag.tools = {};
tag["second"] = () => "";
function shadow(tag: any) {
  tag.stable = null;
}
tag["nested"].unsafe = () => "";
tag.dynamic[key].unsafe = () => "";
const alias = tag;
alias.changed = () => "";
function inner() {
  const next = alias.nested;
  next.replaced = () => "";
}
function shadowAlias(alias: any) {
  alias.stable = null;
}
