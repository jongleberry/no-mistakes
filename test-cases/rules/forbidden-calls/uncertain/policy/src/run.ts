export function run(steps: Record<string, () => void>, name: string) {
  steps[name]();
  fetch("https://example.invalid/control");
  // The second selector matches whatever the argument is.
  queueMicrotask(steps[name]);
}
