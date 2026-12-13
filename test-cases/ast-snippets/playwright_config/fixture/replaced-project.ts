const profile = { projects: [{ testDir: "browser" }] };
profile.projects[0] = { testDir: "desktop" };
export default { ...profile };
