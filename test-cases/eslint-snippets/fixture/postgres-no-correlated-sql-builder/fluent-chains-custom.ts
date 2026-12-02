import sql from "sql-template-strings";

type CustomBuilder = {
  where(text: unknown): CustomBuilder;
  andWhere(text: unknown): CustomBuilder;
  withParam(value: unknown): CustomBuilder;
  clone(): CustomBuilder;
};

export function customFluentChain(query: CustomBuilder, access: string, x: unknown) {
  if (access === "owned") {
    query.where(sql`account_id = $1`).withParam(x).andWhere(sql`active = true`);
  }
  return query;
}

export function customUnknownFluentMethod(query: CustomBuilder, access: string) {
  if (access === "owned") {
    query.clone().andWhere(sql`active = true`);
  }
  return query;
}
