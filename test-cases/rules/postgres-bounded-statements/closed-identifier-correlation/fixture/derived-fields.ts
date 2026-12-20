import { query } from "@example/db";

const groups = [{ name: "", scales: ["users", "posts"] }] as const;
const ROWS = groups.flatMap(group => group.scales.map(scale => `${group.name}${scale}`));
for (const table of ROWS) query(`SELECT 1 FROM ${table} FOR UPDATE`);
