import { test, expect } from "vitest";
import { load } from "./src/routes/weather/+page.server";
test("load", () => expect(load().degrees).toBe(17));
