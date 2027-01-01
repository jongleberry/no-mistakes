import sql, { type SQLStatement } from "sql-template-strings";

type BranchMode = "unreviewed" | "latest";

export function firstBranch(ownerId: string, hours: number): SQLStatement {
  return sql`SELECT o.id FROM owner_actions o WHERE o.owner_id = ${ownerId} AND o.created_at > ${hours}`;
}

export function secondBranch(ownerId: string, hours: number, mode: BranchMode): SQLStatement {
  return actionLabel(mode)
    .append(sql` FROM owner_actions o WHERE o.owner_id = ${ownerId} AND o.created_at > ${hours}`)
    .append(emptyLatest(mode));
}

function actionLabel(mode: BranchMode): SQLStatement {
  return (mode === "unreviewed" ? sql`SELECT NULL AS label` : sql`SELECT label`).append(sql``);
}

function emptyLatest(mode: BranchMode): SQLStatement {
  if (mode === "latest") return sql``;
  return sql` AND NOT EXISTS (SELECT 1 FROM owner_actions u WHERE u.id = o.id)`;
}
