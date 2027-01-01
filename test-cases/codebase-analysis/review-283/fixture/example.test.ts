import { test } from "./wrapper"; test("example", () => {}, {retry: 2});
import { test as unrelated } from "./other"; unrelated("x", () => {}, {retry: 5});
