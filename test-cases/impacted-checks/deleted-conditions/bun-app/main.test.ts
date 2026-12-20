import { value } from "./main";
import { expect, test } from "vitest";
test("loads the runtime export", () => expect(value).toBeTruthy());
