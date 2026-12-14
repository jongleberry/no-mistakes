const readLocal = () => [{ name: "mod", include: ["backend/mod.test.mts"] }];

function makeProjects() {
  const settings = { label: "local" };
  const readLocal = () => {
    const inner = `${settings.label}`;
    return [{ name: inner, include: ["backend/unit.test.mts"] }];
  };
  return readLocal();
}

export default { test: { projects: makeProjects() } };
