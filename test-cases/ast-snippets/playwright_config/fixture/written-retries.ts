const profile = { retries: 0, projects: [{ testDir: "desktop" }] };
profile.retries = 2;
profile["workers"] = 1;
export default { ...profile };
