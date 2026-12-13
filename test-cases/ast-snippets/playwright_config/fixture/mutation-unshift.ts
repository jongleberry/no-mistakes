const profile = { projects: [{ testDir: "browser" }, { testDir: "desktop" }] };
profile.projects.unshift(extra);
export default { ...profile };
