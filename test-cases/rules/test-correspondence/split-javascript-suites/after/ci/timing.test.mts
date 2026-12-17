import assert from "node:assert/strict";
import { limitMs } from "./timing.mts";
assert.equal(limitMs, 5_000);
