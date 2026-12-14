export const settings = {
  get count() {
    return 1;
  },
};

export function makeProjects() {
  const projects = [{ test: { name: "plain", include: ["backend/good.test.mts"] } }];
  const count = projects.push({ test: { name: "mocks", include: ["backend/good.mock.test.mts"] } });
  return projects;
}
