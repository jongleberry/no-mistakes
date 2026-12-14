module.exports = {
  projects: [{ test: { name: "smoke", include: ["backend/smoke.test.mts"] } }],
  ci: {
    projects: [{ test: { name: "unit", include: ["backend/unit.test.mts"] } }],
  },
};
