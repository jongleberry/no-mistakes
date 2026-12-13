export function makeBase(options: object) {
  return { ...options, projects: [{ testDir: "desktop" }] };
}
