import { readFileSync } from "@example/storage";
import { query } from "@example/db";

const claim = readFileSync(new URL("./claim.sql", import.meta.url), "utf8");

export async function run(id: string) {
  await query(claim, [id]); // GAP
}
