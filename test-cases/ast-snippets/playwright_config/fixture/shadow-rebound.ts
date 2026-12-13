const profile = { projects: [{ testDir: "browser" }] };
function configure(profile) {
  profile = { projects: [] };
}
configure(profile);
export default { ...profile };
