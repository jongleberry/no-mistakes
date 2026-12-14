function configure(options: object, mode: string) {
  return mode === "local" ? options : { ...options, projects: [] };
}
export default configure({ projects: [{ testDir: "browser" }] }, "local");
