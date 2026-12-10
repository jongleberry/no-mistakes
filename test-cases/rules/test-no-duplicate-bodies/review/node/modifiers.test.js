import { describe, test } from "node:test";

test("valid", () => verifyUnique());
test.concurrent("unsupported concurrent", () => verifyUnique());
test.serial("unsupported serial", () => verifyUnique());
test.parallel("unsupported parallel", () => verifyUnique());
test.skip.only("unsupported chain", () => verifyUnique());
describe.concurrent("unsupported suite", () => {
  test("not registered", () => verifyUnique());
});

test.skip("supported skip", () => verifyDeclared());
test.only("supported only", () => verifyDeclared());
