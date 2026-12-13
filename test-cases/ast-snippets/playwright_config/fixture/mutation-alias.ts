const profile = { projects: [{ testDir: "browser" }, { testDir: "desktop" }] };
const list = profile.projects;
list.pop();
export default { ...profile };
