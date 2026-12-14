import { patterns } from "./vitest-shadowed-import-patterns";

const baseProject = () => ({ test: { include: patterns } });

function makeProjects() {
  const patterns = ["backend/wrong.test.mts"];
  const _unused = patterns;
  return [baseProject()];
}

export default { test: { projects: makeProjects() } };
