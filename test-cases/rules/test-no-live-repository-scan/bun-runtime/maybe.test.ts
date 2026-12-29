import { mock, test } from "bun:test";
import { scan } from "./scan";
if (process.env.MOCK) mock.module("./scan", () => ({ scan: () => [] }));
test("conditional", () => scan());
