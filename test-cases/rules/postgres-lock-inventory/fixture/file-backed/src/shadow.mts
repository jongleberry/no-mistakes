import { readFileSync } from "node:fs";
import { query } from "@example/db";
import { URL } from "@example/storage";

const claim = readFileSync(new URL("./claim.sql", import.meta.url), "utf8");

export async function run(id: string) {
  await query(claim, [id]); // GAP
}
