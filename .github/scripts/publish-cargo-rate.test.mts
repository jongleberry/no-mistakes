// no-mistakes-disable-file test-correspondence -- covers how publish-cargo.mts paces new crate names; its other tests are in publish-cargo.test.mts.
import assert from "node:assert/strict";
import { readFileSync, writeFileSync } from "node:fs";
import { test } from "node:test";
import { publishCargo } from "./publish-cargo.mts";

const metadata = readFileSync(
  new URL("./fixtures/publish-cargo/new-names.json", import.meta.url),
  "utf8",
);
const fixture = JSON.parse(metadata);
const names = fixture.packages.map(({ name }) => name);
const interval = 600_000;

// The registry accepts uploads immediately but can serve a stale sparse entry.
// Neither the clock nor either transport reaches the host.
function simulate({ existing = fixture.existing, published = [], failures = [], lag = 0 } = {}) {
  const accepted = new Set(published);
  const batches = [];
  const sleeps = [];
  const reads = [];
  let elapsed = 0;
  let visibleAt = 0;
  const result = publishCargo("1.2.3", {
    now: () => elapsed,
    wallNow: () => Date.UTC(2030, 0, 1) + elapsed,
    sleep(ms) {
      sleeps.push(ms);
      elapsed += ms;
    },
    writeOutput() {},
    runCurl(args) {
      const name = args.at(-1).split("/").at(-1);
      reads.push(name);
      const visible = accepted.has(name) && (name !== "apple" || elapsed >= visibleAt);
      const present = visible || existing.includes(name);
      writeFileSync(
        args[args.indexOf("--output") + 1],
        present ? JSON.stringify({ vers: visible ? "1.2.3" : "1.2.2" }) : "",
      );
      return { status: 0, stdout: present ? "200" : "404" };
    },
    runCargo(args) {
      if (args[0] === "metadata") return { status: 0, stdout: metadata };
      const batch = names.filter((name) => !args.includes(name));
      const failure = failures[batches.length];
      batches.push({ elapsed, batch });
      for (const name of batch) {
        assert.ok(!accepted.has(name), `duplicate upload of ${name}`);
        if (!failure || failure.accepted?.includes(name)) accepted.add(name);
      }
      if (!failure) return { status: 0 };
      visibleAt = elapsed + lag;
      return { status: 101, stderr: failure.message };
    },
  });
  return { result, batches, sleeps, reads, accepted };
}

test("existing names keep their dependency batches without any rate wait or extra reads", () => {
  const { result, sleeps, batches, reads } = simulate({ existing: names });
  assert.equal(result.exitCode, 0);
  assert.deepEqual(sleeps, []);
  assert.deepEqual(batches, [
    { elapsed: 0, batch: ["seed"] },
    { elapsed: 0, batch: names.slice(1) },
  ]);
  assert.deepEqual(reads, [...names, "seed"]);
});

test("a rate limit on existing names waits and publishes only the crates still missing", () => {
  const { result, sleeps, batches, accepted } = simulate({
    existing: names,
    published: ["seed"],
    failures: [{ message: fixture.updateLimited, accepted: names.slice(1, -1) }],
  });
  assert.equal(result.exitCode, 0);
  assert.deepEqual(sleeps, [120_000]);
  assert.deepEqual(batches[1], { elapsed: 120_000, batch: [names.at(-1)] });
  assert.equal(accepted.size, names.length);
});

test("a rate limit on existing names without a retry time waits one minute", () => {
  const { result, sleeps } = simulate({
    existing: names,
    failures: [{ message: fixture.limited }],
  });
  assert.equal(result.exitCode, 0);
  assert.deepEqual(sleeps, [60_000]);
});

test("a release with only existing names returns any other Cargo failure immediately", () => {
  const { result, sleeps, batches } = simulate({
    existing: names,
    failures: [{ message: "error: failed to verify the package" }],
  });
  assert.equal(result.exitCode, 101);
  assert.deepEqual(sleeps, []);
  assert.equal(batches.length, 1);
});

test("eight new names share five initial slots across batches and refill one every ten minutes", () => {
  const { result, sleeps, batches, accepted } = simulate();
  assert.equal(result.exitCode, 0);
  assert.deepEqual(sleeps, [interval, interval, interval]);
  assert.deepEqual(batches, [
    { elapsed: 0, batch: ["seed"] },
    { elapsed: 0, batch: ["apple", "berry", "cherry", "date", "orchard"] },
    { elapsed: interval, batch: ["fig"] },
    { elapsed: 2 * interval, batch: ["lime"] },
    { elapsed: 3 * interval, batch: ["pear"] },
  ]);
  assert.equal(accepted.size, names.length);
});

test("Cargo's absolute retry time is measured against wall time", () => {
  const { result, sleeps, batches } = simulate({ failures: [{ message: fixture.retryAt }] });
  assert.equal(result.exitCode, 0);
  assert.equal(sleeps[0], 120_000);
  assert.deepEqual(batches[1], { elapsed: 120_000, batch: ["seed"] });
});

test("a 429 without a hint waits one interval and refreshes even unreported uploads", () => {
  const { result, batches, sleeps } = simulate({
    published: ["seed", "fig", "lime", "pear"],
    failures: [{ message: fixture.limited, accepted: ["berry"] }],
  });
  assert.equal(result.exitCode, 0);
  assert.deepEqual(sleeps, [interval]);
  assert.deepEqual(batches[1].batch, ["apple", "cherry", "date", "orchard"]);
});

test("a partial 429 waits for the logged upload and rescans the unlogged one", () => {
  const { result, sleeps, batches } = simulate({
    published: ["seed"],
    failures: [{ message: fixture.partial, accepted: ["apple", "berry"] }],
    lag: 15_000,
  });
  assert.equal(result.exitCode, 0);
  assert.deepEqual(sleeps, [12_000, 1000, 2000, interval, interval]);
  assert.deepEqual(batches[1].batch, ["cherry", "date", "fig", "orchard"]);
});

test("a permanently stale index stops a partial retry before another upload", () => {
  const { result, batches } = simulate({
    published: ["seed"],
    failures: [{ message: fixture.partial, accepted: ["apple"] }],
    lag: Infinity,
  });
  assert.equal(result.exitCode, 101);
  assert.equal(batches.length, 1);
});

test("a fresh run after a partial release skips uploaded versions and counts only missing names", () => {
  const { result, batches, sleeps } = simulate({
    published: ["seed", "apple", "berry", "orchard"],
  });
  assert.equal(result.exitCode, 0);
  assert.deepEqual(batches, [{ elapsed: 0, batch: ["cherry", "date", "fig", "lime", "pear"] }]);
  assert.deepEqual(sleeps, []);
});

test("repeated rate limits stop after five attempts", () => {
  const { result, sleeps } = simulate({ failures: Array(5).fill({ message: fixture.limited }) });
  assert.equal(result.exitCode, 101);
  assert.deepEqual(sleeps, Array(4).fill(interval));
});

test("an excessive Retry-After stops instead of retrying early", () => {
  assert.throws(
    () =>
      simulate({
        published: ["seed"],
        failures: [{ message: fixture.partial.replace("12", "3600") }],
      }),
    /40-minute budget/,
  );
});
