import { expect, jest, test, spyOn } from "bun:test";
import * as runner from "bun:test";
import { enqueueEmail } from "@app/jobs";

jest.useFakeTimers();
test("elapsed", async () => {
  expect(Date.now() - startTime).toBeLessThan(100);
  await expect(enqueueEmail(id)).resolves.toBeUndefined();
  await runner.expect(enqueueEmail(id)).rejects.toThrow();
});
jest.fn(() => enqueueEmail(id));
jest.fn<typeof enqueueEmail>();
spyOn(service, "send").mockImplementation(id => enqueueEmail(id));
runner.spyOn(service, "send").mockImplementationOnce(id => enqueueEmail(id));
const { spyOn: watch, jest: api } = require("bun:test");
watch(service, "send").mockImplementation(id => enqueueEmail(id));
api.fn(() => enqueueEmail(id));
await expect(Promise.resolve("ok")).resolves.not.toThrow();
await expect(Promise.resolve(new Error("bad"))).resolves.not.toThrow();
await expect(loadResult()).resolves.not.toThrow();
