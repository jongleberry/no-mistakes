import { test as check, it } from "vitest";
import { query } from "./db";

check.each(["goods", "boxes"])("scalar", function (table) {
  query(`SELECT * FROM ${table}`);
});

function register(it) {
  it.each(["goods"])("local", (table) => query(`SELECT * FROM ${table}`));
}

const changed = [["goods"]];
changed[0][0] = process.env.TABLE;
it.each(changed)("changed", (table) => query(`SELECT * FROM ${table}`));

it.each([{ column: "red" }, { column: process.env.COLUMN }])("external", ({ column }) =>
  query(`UPDATE paint SET ${column} = 1`),
);

it.each(["goods"])("reassigned", (table) => {
  table = process.env.TABLE;
  query(`SELECT * FROM ${table}`);
});
