import sql from "sql-template-strings";

export function matches(words: string[]) {
  if (words.length > 8) throw new Error("Too many words");
  const filter = sql`TRUE`;
  for (const word of words) {
    filter.append(" AND ");
    filter.append(sql`name LIKE ${`%${word}%`}`);
  }
  return filter;
}

export function rank(term: string) {
  const order = sql` ORDER BY `;
  order.append(sql`CASE WHEN name = ${term} THEN 0 WHEN name LIKE ${term} THEN 1 ELSE 2 END`);
  return order;
}
