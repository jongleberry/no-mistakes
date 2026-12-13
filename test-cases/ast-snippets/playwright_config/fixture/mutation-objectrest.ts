const profile = { projects: [{ testDir: "browser" }, { testDir: "desktop" }] };
({ ...profile.projects } = other);
export default { ...profile };
