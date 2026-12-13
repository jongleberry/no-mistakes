const profile = { projects: [{ testDir: "browser" }, { testDir: "desktop" }] };
profile.projects.shift();
export default { ...profile };
