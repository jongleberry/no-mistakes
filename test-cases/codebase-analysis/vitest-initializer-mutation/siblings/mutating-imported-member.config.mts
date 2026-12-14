import { settings } from "./mutating-helper.mts";
function makeProjects() {
  const count = settings.count;
  return [{ test: { name: "plain", include: ["backend/good.test.mts"] } }];
}
export default { test: { projects: makeProjects() } };
