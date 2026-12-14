const localProjects = [{ name: "local", include: ["backend/good.test.mts"] }];
const ciProjects = [{ name: "ci", include: ["backend/ci.test.mts"] }];
let overrides: Record<string, unknown> = {};
overrides = { web: ciProjects };
const profiles = {
  web: localProjects,
  ...(process.env.CI ? overrides : {}),
};

export default {
  test: {
    projects: profiles.web,
  },
};
