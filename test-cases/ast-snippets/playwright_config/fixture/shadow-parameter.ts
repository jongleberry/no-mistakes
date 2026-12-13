const profile = { projects: [{ testDir: "browser" }] };
function update(profile) {
  profile.projects = [];
}
export default { ...profile };
