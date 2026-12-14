export function defineConfig(options: object, mode: string) {
  return mode === "local" ? options : { ...options, projects: [] };
}
