import { beginTransaction } from "@example/db";
import sql from "sql-template-strings";
import { appendFilter as apply } from "./missing-helper";

export async function run() {
  const tx = await beginTransaction({ isolationLevel: "serializable" });
  const statement = sql`SELECT 1 WHERE true`;
  for (const key of ["a", "b"]) {
    apply(statement, key, tx);
  }
  const next = await beginTransaction();
  apply(statement, "end", next);
}

export async function uncertain(flag: boolean, other: typeof apply) {
  const tx = await beginTransaction();
  const optional = await beginTransaction();
  const statement = sql`SELECT 2`;
  for (const key of ["a", "b"]) {
    if (flag) apply(statement, key, tx);
  }
  for (const key of ["a", "b"]) {
    apply?.(statement, key, optional);
  }
  {
    const shadowed = await beginTransaction();
    let apply = other;
    apply = () => undefined;
    for (const key of ["a", "b"]) {
      apply(statement, key, shadowed);
    }
  }
}
