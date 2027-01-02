import { query } from "@example/db";

export function run(s: string) {
  return query(s);
}
