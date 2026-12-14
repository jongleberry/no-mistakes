const base = { testDir: "fresh" };

function makeProjects() {
  console.log("fresh");
  return [{ ...base }];
}

export default {
  projects: makeProjects(),
};
