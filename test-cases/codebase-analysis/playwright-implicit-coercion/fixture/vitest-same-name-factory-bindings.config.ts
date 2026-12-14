const smokeProject = { test: { name: "smoke", include: ["backend/smoke.test.mts"] } };

function makeProjects() {
  const projects = [{ test: { name: "unit", include: ["backend/unit.test.mts"] } }];
  return projects;
}

const projects = [smokeProject, ...makeProjects()];

export default { test: { projects } };
