import { read } from "@example/db";
import sql from "sql-template-strings";

// Five independent tests have 32 statements that can run, over the limit of 16.
export async function independent(a: boolean, b: boolean, c: boolean, d: boolean, e: boolean) {
  const query = sql`SELECT id FROM independent WHERE true`;
  if (a) query.append(sql` AND a`);
  if (b) query.append(sql` AND b`);
  if (c) query.append(sql` AND c`);
  if (d) query.append(sql` AND d`);
  if (e) query.append(sql` AND e`);
  if (!a) query.append(sql` FOR UPDATE`);
  await read(query);
}
