import fs, { readFileSync as read } from "fs";
import { query } from "@example/db";

export const claim = read(new URL("./claim.sql", import.meta.url), "utf-8"); // LOCK
let mutable = read(new URL("./claim.sql", import.meta.url), "utf8");
const path = new URL("./claim.sql", import.meta.url);
const indirect = read(path, "utf8");
const member = fs.readFileSync(new URL("./claim.sql", import.meta.url), "utf8");
const nested = read(new URL("./nested/claim.sql", import.meta.url), "utf8");
const parent = read(new URL("../claim.sql", import.meta.url), "utf8");
const other = read(new URL("./claim.txt", import.meta.url), "utf8");
const buffer = read(new URL("./claim.sql", import.meta.url));

export async function run(id: string) {
  await query(claim, [id]);
  await query(mutable, [id]); // GAP
  await query(indirect, [id]); // GAP
  await query(member, [id]); // GAP
  await query(nested, [id]); // GAP
  await query(parent, [id]); // GAP
  await query(other, [id]); // GAP
  await query(buffer, [id]); // GAP
}
