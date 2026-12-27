import { test, it as check, describe, expect, vi } from "bun:test";
import * as runner from "bun:test";
import { screen } from "@testing-library/react";
import { enqueueEmail } from "@app/jobs";
import { writeFileSync } from "node:fs";

test.skip("skip", () => {});
check.only("focus", () => {});
describe.todo("later");
runner.test.skipIf(true)("conditional", () => {});
let count = 0;
check("assertions", async () => {
  count++;
  expect(async () => await start()).toThrow();
  expect(Date.now() - startTime).toBeLessThan(100);
  expect(screen.getByText("ready")).toBeDefined();
  expect(value === undefined || typeof value === "object").toBe(true);
  expect(error.message).toBe("failed");
  expect(element.className).toBe("active");
  expect(operation()).toThrow();
  const pending = start();
  await release();
  await expect(pending).rejects.toThrow();
}, 60000);
test("reads", () => expect(count).toBe(1));
vi.mock("./dep", () => ({ a: 1 }));
vi.mocked(service.send).mockImplementation(x => enqueueEmail(x));
vi.fn<typeof enqueueEmail>();
vi.mock("node:fs", () => ({ writeFileSync: vi.fn() }));
writeFileSync("/tmp/fixed", "data");
async function operation() { throw new Error("failure"); }
check.sequential("serial", () => {});
test.for([1])("context", (_, ctx) => ctx.skip());
runner.expect(error.message).toBe("failed");
