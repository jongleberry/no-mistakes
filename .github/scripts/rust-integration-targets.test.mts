import assert from "node:assert/strict";
import { test } from "node:test";
import { integrationTargets } from "./rust-integration-targets.mts";
import metadata from "../../test-cases/rust-validation/fixture/split/metadata.json" with { type: "json" };
import withoutSuites from "../../test-cases/rust-validation/fixture/split/metadata-without-suites.json" with { type: "json" };

test("dedicated suites get their own phase and every other workspace target runs in rest", () => {
  assert.deepEqual(integrationTargets("postgres", metadata), ["suite_cli_postgres"]);
  assert.deepEqual(integrationTargets("rules", metadata), ["suite_cli_rules"]);
  assert.deepEqual(integrationTargets("queries", metadata), ["suite_cli_queries"]);
  assert.deepEqual(integrationTargets("rest", metadata), ["suite"]);
});

test("a new target name lands in rest without a list change", () => {
  const value = structuredClone(metadata);
  value.packages[1].targets.push({ name: "brand_new_suite", kind: ["test"] });
  assert.ok(integrationTargets("rest", value).includes("brand_new_suite"));
});

test("an older source without a dedicated suite has an empty phase", () => {
  assert.deepEqual(integrationTargets("postgres", withoutSuites), []);
  assert.deepEqual(integrationTargets("rest", withoutSuites), ["suite"]);
});

test("an unknown phase or a workspace without integration targets fails", () => {
  assert.throws(() => integrationTargets("unknown", metadata), /Unknown integration phase/);
  assert.throws(
    () => integrationTargets("rest", { workspace_members: [], packages: [] }),
    /no integration test targets/,
  );
});
