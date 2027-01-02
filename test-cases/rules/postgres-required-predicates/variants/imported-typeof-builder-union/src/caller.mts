import sql, { type SQLStatement } from "sql-template-strings";
import { read } from "@example/db";
import { buildLookupLateral } from "./helpers.mts";

function query(rootId: string | SQLStatement, userId: string | null) {
  const statement = sql`SELECT n.id FROM nodes n `;
  statement.append(
    buildLookupLateral("n.id", rootId, { staff: false, userId }, sql`n.needs_lookup`),
  );
  return statement;
}

export async function scalarUnionArm(rootId: string, userId: string | null) {
  return read(query(rootId, userId));
}

export async function unprovenUnion(rootId: string | SQLStatement, userId: string | null) {
  return read(query(rootId, userId));
}

export async function aliasFromParameter(
  rootId: string,
  userId: string | null,
  parentSql: string,
) {
  const statement = sql`SELECT n.id FROM nodes n `;
  statement.append(
    buildLookupLateral(parentSql, rootId, { staff: false, userId }, sql`n.needs_lookup`),
  );
  return read(statement);
}
