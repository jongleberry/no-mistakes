function makeProjects() {
  const projects: unknown[] = [];
  const count = projects.push({ test: { name: "integration", include: ["integration/**/*.test.mts"] } });
  return projects;
}
export default {
  test: {
    include: ["unit/**/*.test.mts"],
    projects: makeProjects(),
  },
};
