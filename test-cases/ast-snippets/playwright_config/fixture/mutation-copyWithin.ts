const profile = { projects: [{ testDir: "browser" }, { testDir: "desktop" }] };
profile.projects.copyWithin(0, 1);
export default { ...profile };
