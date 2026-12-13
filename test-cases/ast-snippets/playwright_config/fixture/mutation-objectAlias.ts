const profile = { projects: [{ testDir: "browser" }, { testDir: "desktop" }] };
const { projects } = profile;
projects.splice(0);
export default { ...profile };
