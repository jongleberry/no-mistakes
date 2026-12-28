import { test } from "bun:test";
import { middle } from "./eager";
test("a", () => { console.log(middle); });
