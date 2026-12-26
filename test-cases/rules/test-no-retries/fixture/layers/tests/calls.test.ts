import { test as nodeTest } from "node:test";
import * as vitest from "vitest";
import { describe, it, suite, test } from "vitest";

const seeded = test.extend({ order: { id: "order-1" } });
const nested = seeded.extend({ user: { id: "user-1" } });

test("plain", { retry: 2 }, () => {});
test.each([1, 2])("each %i", { retry: 2 }, () => {});
it.for([1, 2])("for %i", { retry: 2 }, () => {});
test.concurrent.each([1, 2])("concurrent %i", { retry: 2 }, () => {});
describe.each([1, 2])("describe %i", { retry: 2 }, () => {});
suite("suite", { retry: 2 }, () => {});
test.skipIf(inCI)("skipIf", { retry: 2 }, () => {});
test.runIf(inCI)("runIf", { retry: 2 }, () => {});
seeded("extended", { retry: 2 }, () => {});
nested.only("extended twice", { retry: 2 }, () => {});
test.extend({ order: {} })("extended inline", { retry: 2 }, () => {});
vitest.suite("namespace", { retry: 2 }, () => {});
test.each`
  size
  ${1}
`("tagged $size", { retry: 2 }, () => {});

test.each([1, 2])("no retry %i", { retry: 0 }, () => {});
test.each([{ retry: 2 }])("retry as data", () => {});
nodeTest("another runner", { retry: 2 }, () => {});
{
  const suite = (name: string, options: object) => [name, options];
  suite("not Vitest", { retry: 2 });
}

const { test: check, it: verify } = vitest;
check("renamed", { retry: 2 }, () => {});
verify.each([1])("parameter %i", { retry: 2 }, () => {});
function other(vitest: { test: typeof test }) {
  const { test: check } = vitest;
  check("different runner", { retry: 2 }, () => {});
}
