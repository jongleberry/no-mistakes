import sql from "sql-template-strings";
import { read } from "@example/db";
import { titles } from "./parts";

async function browse(active: boolean, key: string) {
  const prefix = active ? sql`/* active */ SELECT ` : sql`/* all */ SELECT `;
  const statement = titles(prefix, {
    fields: sql`, b.title`,
    link: sql``,
  }).append(sql` WHERE b.id = ${key}`);
  await read(statement.text, statement.values, options);
}

async function hold(active: boolean) {
  const prefix = active ? sql`/* active */ SELECT ` : sql`/* all */ SELECT `;
  const statement = titles(prefix).append(sql` FOR UPDATE`);
  await read(statement.text, statement.values);
}
