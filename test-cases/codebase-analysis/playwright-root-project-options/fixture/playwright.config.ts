const directory = "desktop";
const defaults = { testDir: directory };
const profile = {
  projects: [{ name: "desktop", ...defaults, use: { ...{ testIdAttribute: "data-pw" } } }],
};
export default { projects: [{ testDir: process.env.DIR ?? "browser" }], ...profile };
