const defaults = { retries: 1 };
const profile = { ...defaults, projects: [{ testDir: "desktop" }] };
const alias = profile;
export default { ...defaults, ...alias, ...defaults };
