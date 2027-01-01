import { expectTypeOf, test } from "vitest";
import { count } from "../src/index.js";

test("count", () => expectTypeOf(count).toEqualTypeOf<1>());
