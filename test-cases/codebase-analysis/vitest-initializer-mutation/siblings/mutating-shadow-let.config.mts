const base = [{ test: { name: "plain", include: ["backend/good.test.mts"] } }];
function makeProjects() {
  let base: unknown[];
  const copy = [...base!];
  return [{ test: { name: "plain", include: ["backend/good.test.mts"] } }];
}
export default { test: { projects: makeProjects() } };
