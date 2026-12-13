const profile = { projects: [{ testDir: "browser" }] };
const alias = profile;
alias["projects"] = [{ testDir: "desktop" }];
export default { ...profile };
