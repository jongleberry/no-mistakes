import { describe, it, test } from "node:test";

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

test.describe("supported test.describe", () => {
  test("basic nested case", () => verifyNested());
});
test.describe.only("supported test.describe.only", () => {
  test("only nested case", () => verifyNested());
});
test.describe.skip("supported test.describe.skip", () => {
  test("skip nested case", () => verifyNested());
});
test.only.describe("unsupported opposite order", () => {
  test("unsupported nested case", () => verifyNested());
});

test.todo("test todo", () => verifyTodo());
it.todo("it todo", () => verifyTodo());
