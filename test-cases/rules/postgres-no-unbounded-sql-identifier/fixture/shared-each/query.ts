import { describe } from "vitest";
import { query } from "./db";

const input = process.env.COLUMN;
const rows = [{ column: "red" }];
describe.each(rows)("change", (row) => {
  row.column = input;
});
describe.each(rows)("read", ({ column }) =>
  query(`UPDATE paint SET ${column} = 1`),
);
query(`UPDATE paint SET ${input} = 1`);
describe.each(rows)("environment", ({ column }) => {
  column = process.env.COLUMN;
  query(`UPDATE paint SET ${column} = 1`);
});

const safe = [{ column: "blue" }];
describe.each(safe)("inspect", (row) => console.log(row.column));
describe.each(safe)("unchanged", ({ column }) =>
  query(`UPDATE paint SET ${column} = 1`),
);
