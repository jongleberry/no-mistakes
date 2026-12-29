import { query as direct } from "@synthetic/store";
import { query as named } from "./one";
import { run as chain } from "./two";
import { query as alias } from "@local/entry";
import { query as split } from "./separate";
import { query as unique } from "./star";
import { query as uncertain } from "./ambiguous";
import { query as foreign } from "./other";
import { query as wrapped } from "./wrapper";
import { fetchRows } from "./rename";
import { query as overridden } from "./override";

function query(sql: string) { return sql; }
direct("SELECT id FROM lamps WHERE id IN (1, 2) FOR UPDATE");
named("SELECT id FROM lamps WHERE id IN (1, 2) FOR UPDATE");
chain("SELECT id FROM lamps WHERE id IN (1, 2) FOR UPDATE");
alias("SELECT id FROM lamps WHERE id IN (1, 2) FOR UPDATE");
split("SELECT id FROM lamps WHERE id IN (1, 2) FOR UPDATE");
unique("SELECT id FROM lamps WHERE id IN (1, 2) FOR UPDATE");
uncertain("SELECT id FROM lamps WHERE id IN (1, 2) FOR UPDATE");
foreign("SELECT id FROM lamps WHERE id IN (1, 2) FOR UPDATE");
wrapped("SELECT id FROM lamps WHERE id IN (1, 2) FOR UPDATE");
query("SELECT id FROM lamps WHERE id IN (1, 2) FOR UPDATE");
fetchRows("SELECT id FROM lamps WHERE id IN (1, 2) FOR UPDATE");
overridden("SELECT id FROM lamps WHERE id IN (1, 2) FOR UPDATE");
export function shadow(named: (sql: string) => unknown) {
  return named("SELECT id FROM lamps WHERE id IN (1, 2) FOR UPDATE");
}
