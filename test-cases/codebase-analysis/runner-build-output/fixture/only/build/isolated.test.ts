import { test } from "vitest";
import { isolated } from "./isolated";
test("only in build", () => { void isolated; });
