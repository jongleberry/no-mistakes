import { query, sql } from "@example/db";
import { addConditions } from "./filters";

export async function runFanoutAndEmptyBinds(flag: boolean, id: string) {
  const q0 = sql`WHERE active = true`;
  const q1 = sql`${q0} ${q0} ${q0} ${q0} ${q0} ${q0} ${q0} ${q0} ${q0} ${q0} ${q0} ${q0} ${q0} ${q0} ${q0} ${q0}`;
  const q2 = sql`${q1} ${q1} ${q1} ${q1} ${q1} ${q1} ${q1} ${q1} ${q1} ${q1} ${q1} ${q1} ${q1} ${q1} ${q1} ${q1}`;
  const q3 = sql`${q2} ${q2} ${q2} ${q2} ${q2} ${q2} ${q2} ${q2} ${q2} ${q2} ${q2} ${q2} ${q2} ${q2} ${q2} ${q2}`;
  const q4 = sql`${q3} ${q3} ${q3} ${q3} ${q3} ${q3} ${q3} ${q3} ${q3} ${q3} ${q3} ${q3} ${q3} ${q3} ${q3} ${q3}`;
  const q5 = sql`${q4} ${q4} ${q4} ${q4} ${q4} ${q4} ${q4} ${q4} ${q4} ${q4} ${q4} ${q4} ${q4} ${q4} ${q4} ${q4}`;
  const q6 = sql`${q5} ${q5} ${q5} ${q5} ${q5} ${q5} ${q5} ${q5} ${q5} ${q5} ${q5} ${q5} ${q5} ${q5} ${q5} ${q5}`;
  const q7 = sql`${q6} ${q6} ${q6} ${q6} ${q6} ${q6} ${q6} ${q6} ${q6} ${q6} ${q6} ${q6} ${q6} ${q6} ${q6} ${q6}`;
  await query(sql`SELECT id FROM fanout_items ${q7}`);

  const empty = "";
  addConditions(empty);
  await query(sql`SELECT id FROM empty_bind_users WHERE name = ${empty}`);

  const emptyCopy = empty;
  addConditions(emptyCopy);
  await query(sql`SELECT id FROM empty_copy_users WHERE name = ${emptyCopy}`);

  const opt = flag ? sql`AND active = true` : "";
  addConditions(opt);
  await query(sql`SELECT id FROM opt_branch_orders WHERE 1 = 1 ${opt}`);

  const mixedWhere = sql`active = true`;
  addConditions(mixedWhere);
  await query(sql`SELECT id FROM mixed_cond_orders WHERE ${flag ? mixedWhere : id}`);
}
