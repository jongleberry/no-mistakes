import { mock, test } from "bun:test";
import { run } from "./helper";
if (process.env.MOCK) mock.module("./scan", () => ({ scan: () => [] }));
test("conditional helper replacement", () => run());
