let cached: Array<{ name: string; include: string[] }> | undefined;
const load = () => getProjects();

function resolveProjects() {
  return load();
}

function getProjects() {
  if (cached) {
    return cached;
  }
  const load = () => [{ name: "unit", include: ["backend/unit.test.mts"] }];
  cached = load();
  return resolveProjects();
}

export default { test: { projects: getProjects() } };
