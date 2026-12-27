import { read } from "@example/db";
import sql from "sql-template-strings";
import { matches, rank } from "./search";

export function after(words: string[]) {
  const query = sql`SELECT id FROM widgets WHERE `.append(matches(words));
  return read(query.append(" FOR UPDATE"));
}

export function before(words: string[]) {
  const query = sql`WITH w AS (SELECT * FROM widgets`.append(" FOR SHARE");
  return read(query.append(") SELECT id FROM w WHERE ").append(matches(words)));
}

function locked(words: string[]) {
  if (words.length > 4) throw new Error("Too many words");
  const query = sql`SELECT id FROM widgets WHERE TRUE`;
  for (const word of words) {
    query.append(sql` AND EXISTS (SELECT 1 FROM tags WHERE name LIKE ${word} FOR KEY SHARE)`);
  }
  return query;
}

export function inside(words: string[]) {
  return read(locked(words).append(rank("featured")));
}

function unsafe(words: string[]) {
  if (words.length > 4) throw new Error("Too many words");
  const query = sql`SELECT id FROM widgets ORDER BY `;
  for (const word of words) query.append(word);
  return query;
}

export function dynamic(words: string[], fragment: string) {
  read(unsafe(words));
  return read(sql`SELECT id FROM widgets WHERE `.append(matches(words)).append(fragment));
}
