const profile = { projects: [{ testDir: "browser" }, { testDir: "desktop" }] };
delete profile[key];
export default { ...profile };
