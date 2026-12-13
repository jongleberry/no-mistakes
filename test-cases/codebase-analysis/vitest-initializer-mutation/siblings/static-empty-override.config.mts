const clearProjects = { test: { projects: [] } };
export default {
  test: {
    projects: [{ test: { name: "plain", include: ["backend/good.test.mts"] } }],
  },
  ...clearProjects,
};
