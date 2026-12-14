function getKey() {
  return "name";
}

function makeProjects() {
  console.log("fresh");
  return [{ [getKey()]: "fresh-1", testDir: "fresh" }];
}

export default {
  projects: makeProjects(),
};
