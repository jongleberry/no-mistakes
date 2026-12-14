function makeProjects() {
  const build = () => {
    const name = "browser";
    return [{ name, testDir: "browser" }];
  };
  return build();
}

export default { projects: makeProjects() };
