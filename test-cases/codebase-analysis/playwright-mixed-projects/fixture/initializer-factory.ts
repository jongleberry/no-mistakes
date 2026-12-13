export function build() {
  const projects = [{ testDir: "browser" }];
  const next = (projects[0] = { testDir: "desktop" });
  return projects;
}
