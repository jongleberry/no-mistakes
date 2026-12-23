import { read } from "@example/db";
import sql from "sql-template-strings";

// Inside `with`, `p` can read a getter on `scope`, so two reads can differ.
export function parameterInWith(p, scope) {
  const query = sql`SELECT id FROM parameter_in_with`;
  with (scope) {
    if (p) {
      if (!p) query.append(sql` FOR UPDATE`);
    }
  }
  return read(query);
}

export function constantInWith(load, scope) {
  const c = load();
  const query = sql`SELECT id FROM constant_in_with`;
  with (scope) {
    if (c !== undefined) {
      if (c === undefined) query.append(sql` FOR UPDATE`);
    }
  }
  return read(query);
}
