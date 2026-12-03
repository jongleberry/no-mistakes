import { query } from "@example/db";

export function run(first: string, second: string) {
  // no-mistakes-disable-next-line postgres-lock-inventory: Existing unresolved call.
  query(first);
  query(second);
}
