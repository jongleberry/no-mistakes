import { expect, test } from "vitest";
import { wrap } from "./wrap";
import { invoke } from "@thistle/relay";
test("callback", () => expect(wrap(invoke)).toBeDefined());
