import sql from "sql-template-strings";
import { firstBranch, secondBranch } from "./branches.mts";

export type ActionOptions = {
  windowHours?: number;
  sourceType?: string;
  agentSlug?: string;
  maxConfidence?: number;
  postType?: string;
};

export function buildOwnerActionQuery(
  ownerId: string,
  options: ActionOptions,
  mode: "unreviewed" | "latest",
) {
  const windowHours = options.windowHours ?? 48;
  const sourceType = options.sourceType ?? null;
  const agentSlug = options.agentSlug ?? null;
  const maxConfidence = options.maxConfidence ?? null;
  return sql`/* ownerActions */
    WITH recent AS (`
    .append(firstBranch(ownerId, windowHours))
    .append(sql` UNION ALL`)
    .append(secondBranch(ownerId, windowHours, mode)).append(sql`
    ), filtered AS (
      SELECT * FROM recent
      WHERE (${sourceType}::text IS NULL OR source_type = ${sourceType})
        AND (${agentSlug}::text IS NULL OR moderator_slug = ${agentSlug})
        AND (${maxConfidence}::double precision IS NULL OR confidence_score <= ${maxConfidence})
        AND (${options.postType ?? null}::text IS NULL OR post_type::text = ${options.postType ?? null})
    )
    SELECT * FROM filtered
  `);
}
