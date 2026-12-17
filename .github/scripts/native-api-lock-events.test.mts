import assert from "node:assert/strict";
import { analyzeLockEvents } from "./native-api-lock-events.mts";
import { test } from "node:test";

test("analyzeLockEvents estimates hold and wait times purely from JS call spans", () => {
  const analyzed = analyzeLockEvents([
    {
      request: "checkJson (a)",
      lockKey: "k",
      startedAtMs: 100,
      endedAtMs: 500,
      acquiredAtMs: 999,
      heldMs: 1,
      waitMs: 1,
      blockedBy: [{ request: "fake" }],
    },
    {
      request: "checkJson (b)",
      lockKey: "k",
      startedAtMs: 200,
      endedAtMs: 600,
    },
  ]);
  assert.equal(analyzed[0].acquiredAtMs, 100);
  assert.equal(analyzed[0].waitMs, 0);
  assert.equal(analyzed[0].heldMs, 400);
  assert.deepEqual(analyzed[0].blockedBy, []);
  assert.equal(analyzed[1].acquiredAtMs, 500);
  assert.equal(analyzed[1].waitMs, 300);
  assert.equal(analyzed[1].heldMs, 100);
  assert.equal(analyzed[1].blockedBy.length, 1);
  assert.equal(analyzed[1].blockedBy[0].request, "checkJson (a)");
});
