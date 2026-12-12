const profiles = { ci: { projects: [{ name: "desktop", testDir: "desktop" }] } };
export default {
  get projects() { return []; },
  ...{ projects: [{ name: "web", testDir: "browser" }] },
  ...profiles["ci"],
};
