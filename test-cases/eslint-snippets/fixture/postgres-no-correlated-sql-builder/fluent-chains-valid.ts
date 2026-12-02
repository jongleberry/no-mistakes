import sql from "sql-template-strings";

type Builder = {
  append(text: unknown): Builder;
};

export function threeCallAppendChain(access: string, x: unknown) {
  const query = sql`SELECT id FROM orders`;
  if (access === "owned") {
    query.append(sql`WHERE account_id = $1`).append(x).append(sql`ORDER BY id`);
  }
  return query;
}

export function staticAndTypedFluentChain(query: Builder, access: string, x: unknown) {
  if (access === "owned") {
    (query["append"](sql`WHERE account_id = $1`) as Builder)![`append`](x).append(
      sql`ORDER BY id`,
    );
  }
  return query;
}

export function completeFluentChain(query: Builder, access: string, x: unknown) {
  if (access === "owned") {
    query.append(sql`AND account_id = $1`).append(x).append(sql`ORDER BY id`);
  } else if (access === "member") {
    query.append(sql`AND member_id = $1`).append(sql`ORDER BY id`);
  } else {
    throw new Error("unknown");
  }
  return query;
}
