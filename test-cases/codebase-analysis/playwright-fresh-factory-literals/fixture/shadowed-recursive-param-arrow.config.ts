function makeProjects() {
  return [{ testDir: "legacy" }];
}

function configure() {
  const makeProjects = (makeProjects = () => [{ testDir: "fresh" }]) => [
    ...makeProjects(),
  ];
  return makeProjects();
}

export default { projects: configure() };
