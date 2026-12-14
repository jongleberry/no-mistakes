function defineConfig(options: object, mode: string) {
  return mode === "local" ? options : { ...options, projects: [] };
}
export default defineConfig({ projects: [{ testDir: "browser" }] }, "local");
