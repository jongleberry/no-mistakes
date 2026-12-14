const list = [{ name: "unit", include: ["backend/good.test.mts"] }];
const settings = {
  get label() {
    list.push({ name: "extra", include: ["backend/extra.test.mts"] });
    return "prod";
  },
};

function readProjects() {
  const _label = `${settings.label}`;
  return list;
}

const readProjectsArrow = () => {
  const _label = `${settings.label}`;
  return list;
};

function makeProjects() {
  const settings = { label: "local" };
  const _unused = settings.label;
  return [...readProjects(), ...readProjectsArrow()];
}

export default { test: { projects: makeProjects() } };
