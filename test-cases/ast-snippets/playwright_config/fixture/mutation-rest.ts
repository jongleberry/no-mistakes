const profile = { projects: [{ testDir: "browser" }, { testDir: "desktop" }] };
[...profile.projects] = more;
export default { ...profile };
