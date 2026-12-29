import sql from "sql-template-strings";

export function positions(options, key) {
  return [
    sql`update `.append(options.target).append(sql` set active = true where key = ${key}`),
    sql`select * from `.append(options.schema).append(".events"),
    sql`select * from events where key = `.append(options.value),
    sql`select * from `.append(options[key]),
    sql`select * from `.append(options.source).append(" join ").append(options.other).append(" on true"),
  ];
}

export function templates(options) {
  return [
    sql`select * from ${options.source} where key = ${options.value}`,
    sql`delete from ${options.target}`,
    sql`select * from data_${options.shard}`,
    sql`select * from sql_placeholder_1 where key = ${options.value}`,
    sql`select * from nm_runtime_relation_0_ where key = `.append(options.value),
    sql`select * from `.append(options.source).append(chooseTail()),
    sql`select * from `.append(options.source, options.other),
    sql`select * from `.append(options.source).append(" where ("),
  ];
}
