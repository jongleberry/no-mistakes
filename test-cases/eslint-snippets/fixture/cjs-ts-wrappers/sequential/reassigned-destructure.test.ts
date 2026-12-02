let { test: suite } = require("vitest");
suite = other;
suite.sequential("reassigned", () => {});
let { test } = require("vitest");
test = other;
test.sequential("reassigned name", () => {});
let run = require("vitest").test;
run = other;
run.sequential("reassigned member", () => {});
const vt = require("vitest");
let { test: relayed } = vt;
relayed = other;
relayed.sequential("direct reassigned runner", () => {});
const moduleRelay = relayed;
moduleRelay.sequential("module reassigned runner relay", () => {});
function nestedRegistration() {
  const local = relayed;
  local.sequential("function-local reassigned runner relay", () => {});
}
const memberRelay = run;
memberRelay.sequential("module reassigned member relay", () => {});
function nestedMemberRegistration() {
  const local = run;
  local.sequential("function-local reassigned member relay", () => {});
}
