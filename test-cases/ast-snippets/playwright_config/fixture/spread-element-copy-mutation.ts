const shared = [{ testDir: "browser" }];
const config = { projects: [...shared] };
shared.push({ testDir: "extra" });
export default config;
