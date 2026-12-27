import { read } from "@example/db";
import sql from "sql-template-strings";

function nonempty(words: string[]) {
  if (!words.length) return sql`SELECT 1`;
  if (words.length > 1) throw new Error("Too many words");
  if (!words.length) return sql`SELECT id FROM widgets FOR UPDATE`;
  const query = sql`SELECT id FROM widgets WHERE TRUE`;
  for (const word of words) query.append(sql` AND name LIKE ${word}`);
  return query.append(" FOR SHARE");
}

function empty(words: string[]) {
  if (words.length) return sql`SELECT 1`;
  if (words.length > 1) throw new Error("Too many words");
  if (words.length) return sql`SELECT id FROM widgets FOR UPDATE`;
  return sql`SELECT id FROM widgets FOR KEY SHARE`;
}

export function search(words: string[]) {
  read(nonempty(words));
  return read(empty(words));
}
