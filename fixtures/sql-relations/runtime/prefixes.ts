import sql from "sql-template-strings";

export function prefixes(config, active, suffix) {
  const closed = sql`select * from `.append(config.closed);
  closed.append(" where active");
  closed.append(suffix);

  const nested = sql`select * from `.append(config.nested);
  nested.append(sql` where active`.append(" limit 1"));

  const optional = sql`select * from `.append(config.optional);
  if (active) optional.append(" where active");
  optional.append(suffix);

  const literal = sql`select * from `.append(config.literal);
  literal.append(" .events");
  const tagged = sql`select * from `.append(config.tagged);
  tagged.append(sql` /* schema */ .events`);
  const choice = sql`select * from `.append(config.choice);
  choice.append(active ? " where active" : "-- schema\n.events");
  const split = sql`select * from `.append(config.split);
  split.append(" ").append(".events");
  const other = sql`select * from `.append(config.other);
  other.append(active ? sql` /* schema */ .items` : " limit 1");
  const comment = sql`select * from `.append(config.comment);
  comment.append("/* clause */ where active");
  return [closed, nested, optional, literal, tagged, choice, split, other, comment];
}
