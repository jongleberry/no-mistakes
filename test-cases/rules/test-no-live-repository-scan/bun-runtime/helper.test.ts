import { mock, test } from "bun:test";
import { run } from "./helper";
mock.module("./scan", () => ({ scan: () => [] }));
test("mock through a helper", () => run());
