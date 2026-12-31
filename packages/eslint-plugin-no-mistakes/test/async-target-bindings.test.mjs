import assert from "node:assert/strict";
import { it } from "vitest";
import { require } from "./helpers.mjs";

const { findVariable, resolveRuntimeVariable } = require("../src/rules/async-target-bindings");

it("uses indexed bindings and continues past type-only shadows into array-only scopes", () => {
  const outer = { name: "send", defs: [{ type: "Variable" }] };
  const type = { name: "send", defs: [{ type: "Type" }] };
  const inner = {
    set: new Map([["send", type]]),
    get variables() {
      throw new Error("Unexpected linear scan of an indexed scope");
    },
    upper: { variables: [outer] },
  };
  const context = { sourceCode: { getScope: () => inner } };
  assert.equal(findVariable(inner, "send"), type);
  assert.equal(findVariable(inner, "missing"), null);
  assert.equal(resolveRuntimeVariable({ name: "send" }, context), outer);
});
