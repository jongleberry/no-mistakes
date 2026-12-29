import { mock, test } from "bun:test";
import { run } from "./helper";
if (process.env.MOCK) mock.module("./scanner", () => ({ list: () => [] }));
test("scanner", () => run());
