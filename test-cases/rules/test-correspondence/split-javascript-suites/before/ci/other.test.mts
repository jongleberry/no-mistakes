import assert from "node:assert/strict";
import { eventName } from "./trace.mts";
assert.equal(eventName, "lock-wait");
