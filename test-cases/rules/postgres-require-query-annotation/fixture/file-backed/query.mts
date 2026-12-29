import { readFileSync } from "node:fs";
import { read } from "@example/db";

const named = readFileSync(new URL("./named.sql", import.meta.url), "utf8");
const unnamed = readFileSync(new URL("./unnamed.sql", import.meta.url), "utf8");

export async function find(id: string) {
  await read(named, [id]);
  await read(unnamed, [id]);
}
