const profile = { projects: [{ testDir: "browser" }, { testDir: "desktop" }] };
profile.projects.pop();
export default { ...profile };
