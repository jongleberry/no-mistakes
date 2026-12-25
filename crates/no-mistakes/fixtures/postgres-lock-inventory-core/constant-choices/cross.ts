import sql from "sql-template-strings";
import { query } from "@example/db";
import { eligibilityFilter, type Options } from "./filters";

export async function crossOpaque(id: string, options?: Options) {
  const statement = sql`SELECT `;
  statement
    .append(eligibilityFilter("p", options))
    .append(sql` AS a FROM posts p WHERE p.id = ${id} FOR UPDATE`);
  await query(statement);
}

export async function crossLiteral(id: string) {
  const statement = sql`SELECT `;
  statement
    .append(eligibilityFilter("p", { includeAwaitingApproval: true }))
    .append(sql` AS a FROM posts p WHERE p.id = ${id} FOR UPDATE`);
  await query(statement);
}

export async function crossAbsent(id: string) {
  const statement = sql`SELECT `;
  statement
    .append(eligibilityFilter("p"))
    .append(sql` AS a FROM posts p WHERE p.id = ${id} FOR UPDATE`);
  await query(statement);
}
