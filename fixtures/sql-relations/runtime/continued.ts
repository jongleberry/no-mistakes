import sql from "sql-template-strings";

export function events(config) {
  const q = sql`select * from `.append(config.schema);
  q.append(".events");
  return q;
}
