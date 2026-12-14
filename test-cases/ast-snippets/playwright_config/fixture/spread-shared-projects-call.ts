const shared = [{ testDir: "browser" }];
const base = { projects: shared };
const config = { ...base };
shared.push({ testDir: "extra" });
export default config;
