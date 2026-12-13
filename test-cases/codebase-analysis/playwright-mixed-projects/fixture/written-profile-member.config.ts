const profiles = { workers: { projects: [{ testDir: "browser" }] } };
profiles.workers.projects = [{ testDir: "desktop" }];
export default { ...profiles.workers };
