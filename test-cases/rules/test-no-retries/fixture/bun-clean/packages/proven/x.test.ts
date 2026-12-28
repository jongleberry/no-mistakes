import { test } from "bun:test";

const override = { retry: 0 };
test("const override", () => {}, override);
test("literal override", () => {}, { retry: 0 });
test("spread then retry", () => {}, { ...{}, retry: 0 });
