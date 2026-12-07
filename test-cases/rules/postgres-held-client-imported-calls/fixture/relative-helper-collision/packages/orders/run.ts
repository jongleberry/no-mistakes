import { pool } from "../../src/db";
import { loadLines } from "../../src/order-lines";
import { withTransaction } from "./src/tx";

export async function run(id: string) {
  return withTransaction(pool, async () => {
    return loadLines(pool, id);
  });
}
