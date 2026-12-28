import { test } from "bun:test";

const empty = {};
test("const empty", () => {}, empty);
test("object spread empty", () => {}, { ...empty });
