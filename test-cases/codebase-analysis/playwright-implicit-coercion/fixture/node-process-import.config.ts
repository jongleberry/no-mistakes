import process from "node:process";

const list = [{ name: "browser", testDir: "browser" }];

function makeProjects() {
  const _ci = `${process.env.CI ?? "local"}`;
  return list;
}

export default {
  projects: makeProjects(),
  ...(process.env.CI && { retries: 1 }),
};
