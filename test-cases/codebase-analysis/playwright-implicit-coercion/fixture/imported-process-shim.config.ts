import process from "./process-shim";

const list = [{ name: "browser", testDir: "browser" }];

function makeProjects() {
  const _ci = `${process.env.CI}`;
  return list;
}

export default {
  projects: makeProjects(),
};
