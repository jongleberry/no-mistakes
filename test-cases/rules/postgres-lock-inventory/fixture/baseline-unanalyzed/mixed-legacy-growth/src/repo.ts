import { query } from "@example/db";

export function run(first: string, second: string) {
  query(first);
  query("SELECT FROM ???;");
  query(second);
}
