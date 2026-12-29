export function forEachRole(run: (role: string) => void) {
  run("editor");
}

export function forGroup(name: string, run: (role: string) => void) {
  run(name);
}
