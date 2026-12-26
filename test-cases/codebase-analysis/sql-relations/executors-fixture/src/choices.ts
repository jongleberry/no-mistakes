import { query, read } from "@example/db";
import * as db from "@example/db";
import { query as otherQuery } from "@example/other";
import * as otherDb from "@example/other";

declare function fallback(sql: string): Promise<void>;

export async function runChoices(
  flag: boolean,
  dynamicSql: string,
  maybeQuery: typeof fallback | null,
) {
  const exec = flag ? query : fallback;
  await exec("SELECT id FROM choice_lit");
  await exec(dynamicSql);
  const fallbackExec = maybeQuery ?? query;
  await fallbackExec("SELECT id FROM choice_nullish");
  await (flag ? query : fallback)("SELECT id FROM choice_inline");
  await (flag ? db.read : fallback)("SELECT id FROM choice_ns_inline");
  const mixedNs = flag ? db : otherDb;
  await mixedNs.read("SELECT id FROM choice_mixed_ns");

  const both = flag ? query : read;
  await both("SELECT id FROM choice_both");

  const neither = flag ? otherQuery : fallback;
  await neither("SELECT id FROM ghost_choice");
  await neither(dynamicSql);

  await (otherDb ?? db).read("SELECT id FROM choice_nullish_ns");
  await (otherDb || db).read("SELECT id FROM choice_or_ns");
  const fallbackNs = otherDb ?? db;
  await fallbackNs.read("SELECT id FROM choice_fallback_ns");
  await (otherDb ?? otherDb).read("SELECT id FROM ghost_nullish_ns");
  await (db && otherDb).read("SELECT id FROM ghost_and_ns");
}
