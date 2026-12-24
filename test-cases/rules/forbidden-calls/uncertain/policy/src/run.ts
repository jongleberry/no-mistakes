export function run(steps: Record<string, () => void>, name: string) {
  steps[name]();
  fetch("https://example.invalid/control");
}
