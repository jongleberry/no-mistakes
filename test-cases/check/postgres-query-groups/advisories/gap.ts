import { query } from "@example/db";

export function unreadable(text: string) {
  return query(text);
}
