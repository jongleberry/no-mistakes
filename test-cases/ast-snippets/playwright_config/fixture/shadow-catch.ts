const profile = { projects: [{ testDir: "browser" }] };
try {
  readProfile();
} catch (profile) {
  profile.projects = [];
}
export default { ...profile };
