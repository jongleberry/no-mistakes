import sql, { type SQLStatement } from "sql-template-strings";
import { read } from "@example/db";

function expand(seed: SQLStatement, detail?: { fields: SQLStatement; link: SQLStatement }) {
  const draft = seed.append(sql`b.id`);
  if (detail) draft.append(detail.fields);
  draft.append(sql` FROM books b`);
  if (detail) draft.append(detail.link);
  return draft;
}

async function lookup(byName: boolean, key: string) {
  const prefix = byName ? sql`/* name */ SELECT ` : sql`/* code */ SELECT `;
  const statement = expand(prefix, {
    fields: sql`, b.title IS NOT NULL AS titled`,
    link: sql``,
  }).append(sql` WHERE b.id = ${key}`);
  await read<Book>(statement.text, statement.values, options);
}

async function reserve(byName: boolean) {
  const prefix = byName ? sql`/* hold */ SELECT ` : sql`/* take */ SELECT `;
  const statement = expand(prefix).append(sql` FOR UPDATE`);
  await read(statement.text, statement.values);
}

async function list() {
  const statement = expand(sql`SELECT `, {
    fields: sql`, a.name`,
    link: sql` JOIN authors a ON a.id = b.author_id`,
  });
  await read(statement.text, statement.values);
}

async function unknown(link: SQLStatement) {
  const statement = expand(sql`SELECT `, { fields: sql`, b.title`, link });
  await read(statement.text, statement.values);
}
