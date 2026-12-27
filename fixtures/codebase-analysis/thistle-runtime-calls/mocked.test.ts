import { expect, test, vi } from "vitest";
import { read } from "@thistle/sprig";
vi.mock("@thistle/sprig", () => ({ read: () => [] }));
test("mocked", () => expect(read()).toEqual([]));
