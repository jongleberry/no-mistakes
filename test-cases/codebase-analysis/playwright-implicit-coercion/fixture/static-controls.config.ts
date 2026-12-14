const list = [{ name: "browser", testDir: "browser" }];

function makeProjects() {
  const mode = process.env.CI ?? "local";
  const und = undefined;
  const cond = list[0].name === "browser" ? "a" : "b";
  const tag = `report-${mode}-${1 + 2}-${und}-${cond}-${typeof cond}-${+1}`;
  const strictEq = process.env.CI === "1";
  const negated = !process.env.SKIP;
  const _meta = `${tag}-${strictEq}-${negated}-${list.length}`;
  return list;
}

export default {
  projects: makeProjects(),
  ...(process.env.CI && { retries: 2 }),
  ...(process.env.CI ? { ...{ retries: 2 } } : { helper() { return 5; } }),
  ...(process.env.CI === "1" ? { reporter: [["html", { open: "never" }]] } : {}),
  ...(typeof list === "object" && { quiet: !process.env.VERBOSE }),
};
