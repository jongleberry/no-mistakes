import sql from "sql-template-strings";

export const columns = sql` RETURNING id, label`;
export const lock = sql` FOR UPDATE`;
export const unknown = runtime();
export const changed = sql` WHERE archived`;
export const local = sql` WHERE visible`;
local.append(" FOR SHARE");
