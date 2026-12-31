import { expect, test } from "@playwright/test";
import { a } from "./helper";
test("a", async () => expect(a).toBe(1));
