export function retry(task: () => void) {
  task();
}
