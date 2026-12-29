import { mock } from "bun:test";
mock.module("./literal", () => ({ inventory: () => [] }));
import { test } from "bun:test";
import { inventory } from "./literal";
test("direct", () => inventory());
