import { expect, test } from "vitest";
import { chain } from "@thistle/sprig";
import { invoke } from "@thistle/relay";
test("callback", () => expect(chain(invoke)).toBeDefined());
