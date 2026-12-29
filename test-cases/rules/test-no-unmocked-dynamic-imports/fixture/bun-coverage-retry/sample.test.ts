import { test } from "bun:test";
declare function getOptions(): { retry: number };
const options = { retry: 2 };
test("constant", () => {}, options);
const unknown = { retry: Number(process.env.N) };
test("unknown", () => {}, unknown);
const dynamic = getOptions();
test("dynamic", () => {}, dynamic);
