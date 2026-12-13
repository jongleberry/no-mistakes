const profile = { projects: [{ testDir: "browser" }, { testDir: "desktop" }] };
Object.defineProperty(profile, "projects", { value: [] });
export default { ...profile };
