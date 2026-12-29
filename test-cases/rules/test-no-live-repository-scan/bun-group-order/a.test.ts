import { mock, test } from "bun:test";
import { log } from "./logger";
mock.module("./logger", () => ({ log: () => {} }));
log();
import { run } from "./helper";
test("scanner", () => run());
