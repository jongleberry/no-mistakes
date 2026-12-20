import { query } from "@example/db";

const KINDS = ["user", "post"] as const;
const SIDES = [{ suffix: "s", on: true }, { suffix: "x", on: false }] as const;
SIDES[0].suffix = "x";
const ROWS = KINDS.flatMap(k => SIDES.filter(s => s.on).map(s => ({ table: `${k}${s.suffix}`, col: `${k}_id` })));
for (const r of ROWS) query(`SELECT ${r.col} FROM ${r.table} FOR UPDATE`);
