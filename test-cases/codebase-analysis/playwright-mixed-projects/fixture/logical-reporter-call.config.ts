const projects = [{ testDir: "browser" }];

function addProject() {
  projects.push({ testDir: "desktop" });
  return true;
}

export default {
  projects,
  ...(process.env.CI && { reporter: [["html", { open: addProject() }]] }),
};
