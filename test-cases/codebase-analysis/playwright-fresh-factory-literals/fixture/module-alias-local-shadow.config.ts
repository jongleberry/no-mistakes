const defaults = [{ testDir: "fresh" }];
const shared = defaults;

function makeProjects() {
  const projects = [{ testDir: "wrong" }];
  const defaults = projects;
  return shared;
}

const projects = makeProjects();
export default { projects };
