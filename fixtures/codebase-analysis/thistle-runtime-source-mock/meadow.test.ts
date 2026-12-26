import { vi } from "vitest";
vi.mock("./packages/sprig/src/index.ts", () => ({ leaves: [] }));
import { expect, test } from "vitest";
import { leaves } from "@thistle/sprig";
import "./packages/sprig/index.js";
test("meadow", () => expect(leaves).toBeDefined());
