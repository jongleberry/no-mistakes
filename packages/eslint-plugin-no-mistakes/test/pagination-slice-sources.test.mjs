// no-mistakes-disable-file test-correspondence -- exercises the rule through the plugin registry
import { expect, it } from "vitest";
import { pluginFindings, snapshotDocument } from "./diagnostic-snapshot.mjs";
import { fixture } from "./helpers.mjs";

const rule = "pagination-no-exact-limit-has-next";
const name = "slice-sources.mjs";
const options = { rowProperties: ["rows"], literalFetchSizes: true };

it("snapshots slice caps and slice sources after an exact fetch", async () => {
  const file = `test-cases/eslint-snippets/fixture/${rule}/${name}`;
  const findings = pluginFindings(fixture(`${rule}/${name}`), rule, options, file);
  // Larger caps, successive larger caps, a conditional smaller cap, a cap written before a
  // hoisted helper, caps grown back to the compared size, unknown growth, repeated or
  // indirect growth, a fall-through append, a parenthesized optional push, and loop growth
  // that can repeat or reach the next iteration, and growth in an inner loop whose comparison
  // can repeat without reapplying the slice report; smaller caps even after a known append,
  // the tightest of successive caps, removing splices, a branch that appends and returns,
  // a small cap before an optional push, growth after a comparison outside its loop, growth
  // separated from the comparison by a slice reapplied on every loop iteration, an unbraced
  // append loop followed by an unrecovered return, and foreign lists stay silent.
  expect(findings.map(({ line }) => line)).toEqual([
    4, 29, 41, 49, 56, 70, 76, 88, 105, 113, 122, 145, 160, 166, 206,
  ]);
  await expect(snapshotDocument([{ file, options, findings }])).toMatchFileSnapshot(
    `snapshots/${rule}-slices.snap`,
  );
});

it("snapshots slice caps around caught throws", async () => {
  const name = "slice-throw-reachability.mjs";
  const file = `test-cases/eslint-snippets/fixture/${rule}/${name}`;
  const findings = pluginFindings(fixture(`${rule}/${name}`), rule, options, file);
  // A caught throw that falls through, a finally comparison, a comparison inside the catch,
  // loop re-entry, a break to the check, a finalizer break overriding a return, nested recovery,
  // nested-loop recovery, inner-loop repetition, middle-loop recovery, initial or intermediate
  // finalizer cleanup recovery, cleanup that survives a partial finalizer mask, cleanup rethrown by a local catch, a recoverable
  // awaited fallback, locally caught awaited fallbacks that can still repeat, a caught throwing return expression, a
  // throwing fallback recovered by an outer catch, finalizer cleanup skipped by a pending unlabeled or labeled break or a pending throw,
  // implicitly throwing finalizer cleanup recovered outside, a throwing property access in a return, a throwing mutation statement,
  // an implicitly throwing recovered handler return, tagged-template or yielding fallbacks
  // recovered by an outer catch, an escaped fallback object read, a destructuring catch
  // binding failure in a finalizer, a call invoked only after the append, post-append
  // failures in an `if` test or taken conditional branch, an accessor fallback read, a
  // method receiver that can redefine the fallback property, a failed member assignment,
  // iterator continuation, non-iterable spread, array destructuring, a failed const assignment, a skipped switch initializer,
  // and a fallback read inside a hoisted function report;
  // returning catches, checks left inside the skipped try, outer-function finalizers, fallback
  // returns after a catch, fallback returns after an outer catch or nested outer catch, awaited
  // fallback returns without recovery, unrecovered rethrows, unbraced nested outer loops,
  // middle-loop fallback returns, initial or intermediate finalizer cleanup without recovery,
  // with a local catch, masked by an unconditional finalizer return or looped return, or hidden in an unreachable
  // local catch, locally recovered awaited fallbacks that still return, a plain return, an unconditional plain fallback after a
  // throw or throwing return expression (with or without an outer catch), finalizer cleanup followed by a plain fallback without a
  // pending jump or throw, with the pending throw handled by its own catch, with the pending throw escaping uncaught or into a
  // returning catch, with only a locally consumed unlabeled or labeled break, normally completing finalizer cleanup,
  // jumps earlier in the throw's own finalizer, pre-append condition failures, a safe read from
  // a local object literal that never escapes, a simple identifier catch binding, and failures
  // confined to a mutually exclusive conditional branch, and direct object-literal fallback reads
  // stay silent.
  expect(findings.map(({ line }) => line)).toEqual([
    8, 17, 53, 65, 85, 99, 157, 195, 241, 282, 317, 364, 444, 461, 481, 546, 572, 640, 686, 729,
    745, 775, 789, 878, 910, 932, 941, 954, 984, 1001, 1027, 1052, 1061, 1080, 1113, 1133, 1150,
    1162, 1171, 1191, 1201, 1218, 1242, 1253, 1284,
  ]);
  await expect(snapshotDocument([{ file, options, findings }])).toMatchFileSnapshot(
    `snapshots/${rule}-throws.snap`,
  );
});

it("snapshots slice caps in try blocks and switch cases", async () => {
  const rows = ["slice-try.mjs", "slice-switch.mjs"].map((fixtureName) => {
    const file = `test-cases/eslint-snippets/fixture/${rule}/${fixtureName}`;
    return {
      file,
      options,
      findings: pluginFindings(fixture(`${rule}/${fixtureName}`), rule, options, file),
    };
  });
  // Guaranteed caps in a no-catch try and in the same switch case stay silent. Caps that a
  // catch, condition, different case, or intervening append can skip or invalidate still report.
  expect(rows.map(({ findings }) => findings.map(({ line }) => line))).toEqual([
    [14, 24, 33],
    [17, 29, 40],
  ]);
  await expect(snapshotDocument(rows)).toMatchFileSnapshot(`snapshots/${rule}-control-flow.snap`);
});
