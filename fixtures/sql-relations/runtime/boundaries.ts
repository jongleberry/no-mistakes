import sql from "sql-template-strings";

export function boundaries(config, suffix) {
  const safe = sql`delete from `.append(config.table);
  safe.append(" where id = 1");
  safe.append(" returning id");

  const extended = sql`select * from `.append(config.prefix);
  extended.append("_archive");
  extended.append(" limit 1");

  const unknown = sql`select * from `.append(config.partial);
  unknown.append(suffix);

  const mixed = sql`insert into ${config.target} `.append(sql`select * from ${config.schema}`);
  mixed.append(".events");

  const closed = sql`select * from `.append(config.source).append(" where active");
  closed.append(suffix);
  return [safe, extended, unknown, mixed, closed];
}
