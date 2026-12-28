import { test } from "bun:test";

const options = { retry: 0 };
test("variable", () => {}, options);

const base = {};
test("spread", () => {}, { ...base });
