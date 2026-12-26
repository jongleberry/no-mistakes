import { expect } from "vitest";

export function verify(queue, enqueueJob, submit) {
  expect(() => enqueueJob([])).not.toThrow();
  expect(() => queue.enqueueJob(makePayload())).toThrow();
  expect(() => queue["enqueueJob"]({ id: item.id })).not.toThrow();
  expect(() => submit(...jobs)).toThrow();
}

async function enqueueLocal() {}
expect(() => enqueueLocal(makePayload())).not.toThrow();
