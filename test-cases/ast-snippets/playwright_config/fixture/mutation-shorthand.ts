let profile = { projects: [{ testDir: "browser" }, { testDir: "desktop" }] };
({ profile } = other);
export default { ...profile };
