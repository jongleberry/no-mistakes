import sql from "sql-template-strings";
import { read } from "@example/db";
import { buildOwnerActionQuery, type ActionOptions } from "./query-builder.mts";

export async function searchOwnerActions(ownerId: string, options: ActionOptions = {}) {
  const baseQuery = buildOwnerActionQuery(ownerId, options, "unreviewed");
  const query = sql`/* searchOwnerActions */ WITH filtered_actions AS (
      `.append(baseQuery).append(sql`
    ) SELECT * FROM filtered_actions WHERE true`);
  const { rows } = await read(query);
  return rows;
}
