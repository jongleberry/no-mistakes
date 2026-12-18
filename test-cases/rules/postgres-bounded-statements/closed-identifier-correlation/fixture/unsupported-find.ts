import { query } from "@example/db";

const rows = [{ table: "a_votes" }, { table: "b_votes" }] as const;
const selected = "a_votes";
const matches = (row: typeof rows[number]) => row.table === selected;

const byReference = rows.find(matches);
const withContext = rows.find(matches, {});
const withIndex = rows.find((row, index) => index === 0);
const byPattern = rows.find(({ table }) => table === selected);
const byTruth = rows.find(row => row.table);
const reversed = rows.find(row => selected === row.table);
const nested = rows.find(row => row.table.length === 7);
const unequal = rows.find(row => row.table !== selected);
const computed = rows.find(row => row.table === selected.toString());
if (!computed) throw new Error("missing");
const { table } = computed;
query(`SELECT * FROM ${table} FOR UPDATE`);
