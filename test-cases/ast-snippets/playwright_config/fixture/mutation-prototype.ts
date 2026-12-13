const profile = { projects: [{ testDir: "browser" }, { testDir: "desktop" }] };
Object.setPrototypeOf(profile, defaults);
export default { ...profile };
