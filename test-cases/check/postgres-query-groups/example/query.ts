import { query } from "@example/db";

export function run(text: string) {
  return query(text);
}
