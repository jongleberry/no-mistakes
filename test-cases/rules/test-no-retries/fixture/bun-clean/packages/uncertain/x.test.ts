import { test } from "bun:test";
import { makeOptions } from "./options";

test("built options", () => {}, makeOptions());
test("object spread built", () => {}, { ...makeOptions() });
const key = "timeout";
test("computed key", () => {}, { [key]: 5000 });
