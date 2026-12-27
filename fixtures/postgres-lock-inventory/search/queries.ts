import { read } from "@example/db";
import sql from "sql-template-strings";
import { matches, rank } from "./search";

export function search(words: string[]) {
  return read(sql`SELECT id FROM widgets WHERE `.append(matches(words)));
}

export function ranked(term: string) {
  return read(sql`SELECT id FROM widgets`.append(rank(term)));
}
