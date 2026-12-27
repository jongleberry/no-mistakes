import sql from "sql-template-strings";

export function bounded(words: string[]) {
  if (words.length > 1) throw new Error("Too many words");
  const query = sql`SELECT 1`;
  for (const word of words) query.append(sql` WHERE name LIKE ${word}`);
  return query;
}

export function large(words: string[]) {
  if (words.length > 16) throw new Error("Too many words");
  const query = sql`SELECT 1`;
  for (const word of words) query.append(sql` WHERE name LIKE ${word}`);
  return query;
}

export function minimum(words: string[]) {
  if (words.length < 1) throw new Error("Missing word");
  const query = sql`SELECT 1`;
  for (const word of words) query.append(sql` WHERE name LIKE ${word}`);
  return query;
}
