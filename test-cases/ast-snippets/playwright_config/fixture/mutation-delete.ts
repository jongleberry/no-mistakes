const profile = { projects: [{ testDir: "browser" }, { testDir: "desktop" }] };
delete profile.projects[0];
export default { ...profile };
