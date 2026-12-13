const profile = { projects: [{ testDir: "browser" }] };
{
  const profile = { projects: [] };
  profile.projects.push({ testDir: "other" });
}
export default { ...profile };
