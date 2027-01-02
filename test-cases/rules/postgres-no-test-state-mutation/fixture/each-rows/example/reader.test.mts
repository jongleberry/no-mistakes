import { describe, it as check } from "vitest";
import { items as cases } from "./items.mts";

describe.each(cases)("case $kind", ({ kind }) => {
  check.each(cases.filter(row => row.kind !== "a"))("peer", async ({ relation }) => {
    compare(kind, relation);
  });
});
