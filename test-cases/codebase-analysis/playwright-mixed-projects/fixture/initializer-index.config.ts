const data = { testDir: "browser" };
function makeProjects() {
  const projects = [data];
  const alias = projects;
  const count = alias["length"];
  const dir = alias[0].testDir;
  const first = { ...projects["0"] };
  const numeric = { ...alias[0] };
  const options = { projects, first };
  const nested = { ...options.projects[0] };
  const copy = [...options["projects"]];
  return projects;
}
export default { projects: makeProjects() };
