function makeProjects() {
  const build = () => {
    const name = "unit";
    return [{ name, include: ["backend/unit.test.mts"] }];
  };
  return build();
}

export default { test: { projects: makeProjects() } };
