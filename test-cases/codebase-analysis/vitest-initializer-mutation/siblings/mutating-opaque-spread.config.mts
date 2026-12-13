declare const unknownIterable: Iterable<unknown>;
function makeProjects() {
  const projects = [{ test: { name: "plain", include: ["backend/good.test.mts"] } }];
  const copy = [...unknownIterable];
  return projects;
}
export default { test: { projects: makeProjects() } };
