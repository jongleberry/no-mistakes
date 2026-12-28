import { test } from "bun:test";

const opts = { retry: 5 };
test("constant", () => {}, opts);
const more = { retry: 6 };
test("spread", () => {}, { ...more });
test("last wins", () => {}, { ...more, retry: 0 });
test("safe", () => {}, { retry: 5, ...{ retry: 0 } });
