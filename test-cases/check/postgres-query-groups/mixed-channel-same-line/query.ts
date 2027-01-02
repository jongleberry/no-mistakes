import { failQuery, adviseQuery } from "@example/db";

export function run(s: string) {
  failQuery(s); adviseQuery(s);
}
