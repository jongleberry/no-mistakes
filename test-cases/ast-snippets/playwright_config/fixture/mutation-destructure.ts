const profile = { projects: [{ testDir: "browser" }, { testDir: "desktop" }] };
({ projects: profile.projects } = other);
export default { ...profile };
