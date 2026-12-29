import { readFileSync } from "node:fs";
import { query } from "@example/db";

const claim = readFileSync(new URL("./claim.sql", import.meta.url), "utf8"); // LOCK
const missing = readFileSync(new URL("./absent.sql", import.meta.url), "utf8");
const dynamic = readFileSync(new URL(process.env.FILE!, import.meta.url), "utf8");
const encoded = readFileSync(new URL("./claim.sql", import.meta.url), "base64");

export async function run(id: string) {
  await query(claim, [id]);
  await query(missing, [id]); // GAP
  await query(dynamic, [id]); // GAP
  await query(encoded, [id]); // GAP
}

URL = class extends URL {
  constructor(_: string, base: string) {
    super("./other.sql", base);
  }
};
const replaced = readFileSync(new URL("./claim.sql", import.meta.url), "utf8");
await query(replaced, ["id"]); // GAP
