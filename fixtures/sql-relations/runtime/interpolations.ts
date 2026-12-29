import sql from "sql-template-strings";

export function statements(options) {
  return [
    sql`select * from ${options.source}`.append(" where active"),
    sql`select * from `.append(sql`${options.source}`),
    sql`insert into ${options.target} `.append(sql`select * from ${options.source}`),
    sql`select * from ${options.schema}`.append(".events"),
    sql`select * from ${options.source}`.append(" where ("),
  ];
}
