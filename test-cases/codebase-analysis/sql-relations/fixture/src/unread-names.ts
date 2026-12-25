import sql from "sql-template-strings";
import { NAME } from "./versions";

export function constraint() {
  const query = sql`INSERT INTO items (a) VALUES (1) ON CONFLICT ON CONSTRAINT `;
  query.append(NAME);
  query.append(sql` DO NOTHING`);
  return query;
}

export function locked() {
  const query = sql`SELECT * FROM items i FOR UPDATE OF `;
  query.append(NAME);
  return query;
}

export function added() {
  const query = sql`ALTER TABLE items ADD COLUMN `;
  query.append(NAME);
  query.append(sql` text`);
  return query;
}

export function dropped() {
  const query = sql`ALTER TABLE items DROP COLUMN `;
  query.append(NAME);
  return query;
}

export function collated() {
  const query = sql`SELECT * FROM items ORDER BY a COLLATE `;
  query.append(NAME);
  return query;
}

export function joined() {
  const query = sql`SELECT * FROM items ORDER`;
  query.append(NAME);
  return query;
}

export function local(name: Fragment) {
  const query = sql`INSERT INTO items (a) VALUES (1) ON CONFLICT ON CONSTRAINT `;
  query.append(name);
  query.append(sql` DO NOTHING`);
  return query;
}
