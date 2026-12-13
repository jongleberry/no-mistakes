const profile = { projects: [{ testDir: "browser" }, { testDir: "desktop" }] };
configure(...profile.projects);
export default { ...profile };
