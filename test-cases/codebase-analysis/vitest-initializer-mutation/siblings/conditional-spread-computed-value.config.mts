const localProjects = [{ name: "local", include: ["backend/good.test.mts"] }];
const ciProjects = () => [{ name: "ci", include: ["backend/ci.test.mts"] }];
const profiles = {
  web: localProjects,
  ...(process.env.CI ? { ci: ciProjects() } : {}),
};

export default {
  test: {
    projects: profiles.web,
  },
};
