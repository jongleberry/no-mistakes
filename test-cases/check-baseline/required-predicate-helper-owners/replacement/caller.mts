import sql from "sql-template-strings";
import { beginTransaction } from "@example/db";
import { buildEligibilityFilter } from "./eligibility.mts";

export async function eligible() {
  const tx = beginTransaction();
  const query = sql`SELECT r.id FROM roots r WHERE true`;
  query.append(buildEligibilityFilter("p", "root"));
  return tx.query(query);
}

export async function alsoEligible() {
  const tx = beginTransaction();
  const query = sql`SELECT r.id FROM roots r WHERE true`;
  query.append(buildEligibilityFilter("p", "root"));
  return tx.query(query);
}
