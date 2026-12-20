import { expect, test } from "bun:test";
import { value } from "@fixture/kit/value";
test("also uses the export", () => expect(value).toBeTruthy());
