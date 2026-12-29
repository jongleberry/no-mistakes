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

export function clauses(config, id, active, suffix) {
  const inline = sql`delete from `.append(config.inline);
  inline.append(sql` where id = ${id}`);

  const bound = sql`select * from `.append(config.bound);
  const clause = sql` where active = ${active}`;
  bound.append(clause);

  const choice = sql`select * from `.append(config.choice);
  choice.append(active ? " where active" : " limit 1");

  const leading = sql`select * from `.append(config.leading);
  leading.append(sql`${suffix} where active`);

  const empty = sql`select * from `.append(config.empty);
  empty.append(sql``);

  const unsafe = sql`select * from `.append(config.unsafe);
  unsafe.append(active ? " where active" : ".events");
  return [inline, bound, choice, leading, empty, unsafe];
}
