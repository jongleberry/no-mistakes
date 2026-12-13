const profile = { projects: [{ testDir: "browser" }, { testDir: "desktop" }] };
profile.projects.fill(extra);
export default { ...profile };
