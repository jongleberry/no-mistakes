const profile = { projects: [{ testDir: "browser" }, { testDir: "desktop" }] };
profile.projects[0].testDir = "other";
export default { ...profile };
