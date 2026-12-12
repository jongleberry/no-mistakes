const defaults = { retries: 1 };
export default {
  get projects() { return []; },
  ...makeOverrides("desktop"),
  ...{ projects: [{ name: "web", testDir: "browser" }] },
  ...defaults,
};
