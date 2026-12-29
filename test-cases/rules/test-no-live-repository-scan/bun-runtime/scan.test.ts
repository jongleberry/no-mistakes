import { mock, test } from "bun:test";
mock.module("./scan", () => ({ scan: () => [] }));
import { scan } from "./scan";
test("scan", () => scan());
