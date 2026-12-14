const list = [{ name: "unit", include: ["backend/good.test.mts"] }];
const process = {
  env: {
    CI: {
      toString() {
        list.push({ name: "extra", include: ["backend/extra.test.mts"] });
        return "1";
      },
    },
  },
};
const tag = `${process.env.CI}`;

function makeProjects() {
  function process() {}
  const _label = `${tag}`;
  return list;
}

export default { test: { projects: makeProjects() } };
