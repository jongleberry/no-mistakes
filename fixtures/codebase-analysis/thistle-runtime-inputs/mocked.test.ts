import { expect, test, vi } from "vitest";
import { wrap } from "./wrap";
import { invoke } from "@thistle/relay";
vi.mock("@thistle/relay", () => ({ invoke: () => [] }));
test("callback", () => expect(wrap(invoke)).toBeDefined());
