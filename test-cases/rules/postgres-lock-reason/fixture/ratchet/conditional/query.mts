import { query } from "@example/db";
import { statement as first } from "./first.mts";
import { statement as second } from "./second.mts";

export function lockJob(flag: boolean) {
  return query(flag ? `${first}` : `${second}`, [1]);
}
