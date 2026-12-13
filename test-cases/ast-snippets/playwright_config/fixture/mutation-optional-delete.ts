const profile = { projects: [{ testDir: "browser" }] };
delete profile?.projects;
export default { ...profile };
