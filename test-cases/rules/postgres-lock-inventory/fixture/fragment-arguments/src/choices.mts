import { sql } from "@example/db";
const clauses = { lock: sql`FOR UPDATE` };
const config = {
  sibling: sql`FOR SHARE`,
  choice: enabled ? clauses : {},
  logical: enabled && clauses,
  inline: enabled ? { lock: sql`FOR UPDATE` } : {},
  plain: enabled ? 10 : 20,
};
export const CHOICE = config.choice;
export const LOGICAL = config.logical;
export const INLINE = config.inline;
export const PLAIN = config.plain;
