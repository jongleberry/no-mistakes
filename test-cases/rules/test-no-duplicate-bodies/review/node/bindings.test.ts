import nodeTest, { it as nodeIt, type test as namedType } from "node:test";
import type { test as importType } from "node:test";
import jestDefault, { test as jestTest } from "@jest/globals";
import { test as customTest } from "./custom-runner";

nodeTest("default import", () => verifyBinding());
nodeIt("named runtime import", () => verifyBinding());
jestTest("named Jest import", () => verifyBinding());
jestDefault("unsupported Jest default", () => verifyBinding());
customTest("custom runner import", () => verifyBinding());
namedType("type-only specifier", () => verifyBinding());
importType("type-only import", () => verifyBinding());

{
  const test = customRegistration;
  test("shadowed global", () => verifyBinding());
}

import { test as bunCase } from "bun:test";
bunCase("first Bun registration", () => verifyRuntime());
bunCase("second Bun registration", () => verifyRuntime());
