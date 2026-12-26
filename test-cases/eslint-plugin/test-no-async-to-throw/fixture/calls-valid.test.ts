import { expect } from "vitest";

function enqueueNow() { throw new Error(); }

export async function verify(queue, enqueueBestEffort, submit) {
  expect(() => enqueueNow()).toThrow();
  expect(() => queue.enqueueJobBestEffort()).not.toThrow();
  expect(() => enqueueBestEffort()).not.toThrow();
  expect(() => queue[submit]()).not.toThrow();
  expect(() => queue.validate()).toThrow();
  await expect(queue.enqueueJob(makePayload())).rejects.toThrow();
  expect(await submit()).toBeUndefined();
}
