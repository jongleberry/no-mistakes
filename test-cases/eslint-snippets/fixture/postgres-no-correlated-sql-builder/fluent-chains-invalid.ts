import sql from "sql-template-strings";
import db from "@example/db";

type Builder = {
  append(text: unknown): Builder;
  clone(): Builder;
};

declare function makeQuery(): Builder;

export function freshBuilderChain(access: string, x: unknown) {
  if (access === "owned") {
    makeQuery().append(sql`WHERE account_id = $1`).append(x).append(sql`ORDER BY id`);
  }
}

export function memberRootChain(access: string, x: unknown) {
  if (access === "owned") {
    db.query.append(sql`WHERE account_id = $1`).append(x).append(sql`ORDER BY id`);
  }
}

export function unknownFluentMethod(query: Builder, access: string) {
  if (access === "owned") {
    query.clone().append(sql`WHERE account_id = $1`);
  }
}

export function brokenMiddleChain(query: Builder, access: string) {
  if (access === "owned") {
    query.append(sql`WHERE account_id = $1`).clone().append(sql`ORDER BY id`);
  }
}

export function correlatedFluentChain(query: Builder, access: string, x: unknown) {
  if (access === "owned") {
    query.append(x).append(sql`AND account_id = $1`);
  }
  if (access === "member") {
    query.append(x).append(sql`AND member_id = $1`);
  }
  return query;
}

export function correlatedArgInFluentChain(query: Builder, other: Builder, access: string) {
  if (access === "owned") {
    query
      .append(sql`WHERE true`)
      .append(other.append(sql`AND account_id = $1`))
      .append(sql`ORDER BY id`);
  }
  if (access === "member") {
    other.append(sql`AND member_id = $1`);
  }
  return query;
}

export function optionalReceiverInFluentChain(query: Builder | undefined, access: string) {
  if (access === "owned") query?.append(sql`AND account_id = $1`).append(sql`ORDER BY id`);
  else if (access === "member") query.append(sql`AND member_id = $1`);
  else throw new Error("unknown");
  return query;
}

export function optionalMethodInFluentChain(query: Partial<Builder>, access: string) {
  if (access === "owned") query.append?.(sql`AND account_id = $1`).append(sql`ORDER BY id`);
  else if (access === "member") query.append(sql`AND member_id = $1`);
  else throw new Error("unknown");
  return query;
}

export function optionalForwarderTerminalInFluentChain(query: Partial<Builder>, access: string) {
  const add = (text: unknown) => query.append(sql`WHERE true`).append?.(text);
  if (access === "owned") add(sql`AND account_id = $1`);
  else if (access === "member") add(sql`AND member_id = $1`);
  else throw new Error("unknown");
  return query;
}

export function optionalForwarderCall(query: Builder, access: string) {
  const add = (text: unknown) => query.append(text);
  if (access === "owned") add?.(sql`AND account_id = $1`);
  else if (access === "member") add(sql`AND member_id = $1`);
  else throw new Error("unknown");
  return query;
}
