import { it, describe } from "vitest";
import { query } from "./db";

it.each([{ column: "red" }, { column: "blue" }])("case", ({ column }) =>
  query(`UPDATE paint SET ${column} = 1`),
);
const cases = [["goods", "sku"], ["boxes", "ref"]] as const;
describe.each(cases)("case", (table, key) =>
  query(`SELECT ${key} FROM ${table}`),
);
