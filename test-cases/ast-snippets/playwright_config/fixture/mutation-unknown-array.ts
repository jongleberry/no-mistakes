const profile = { projects: [{ testDir: "browser" }] };
function configure(profile) { profile.projects.at(0); }
configure(profile);
export default profile;
