const assert = require("node:assert/strict");
const { limitMs } = require("../../ci/timing.mts");
const { eventName } = require("../../ci/trace.mts");

assert.equal(limitMs, 5_000);
assert.equal(eventName, "lock-wait");
