import { vi } from "vitest";
vi.mock("@thistle/sprig", () => ({ leaves: [] }));
import { expect, test } from "vitest";
import { leaves } from "@thistle/sprig";
test("meadow", () => expect(leaves).toBeDefined());
