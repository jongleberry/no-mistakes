import * as patNs from "./vitest-shadowed-import-patterns";

const groups = { shared: ["backend/smoke.test.mts"] };

function makeProjects() {
  const groups = { unit: ["backend/unit.test.mts"] };
  return [{ test: { name: "unit", include: [...groups.unit] } }];
}

const projects = [
  { test: { name: "smoke", include: groups.shared } },
  { test: { name: "ns", include: [...patNs.patterns] } },
  ...makeProjects(),
];

export default { test: { projects } };
