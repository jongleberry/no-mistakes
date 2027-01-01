export async function runTask<T>(
  _label: string,
  options: { task: () => Promise<T> },
): Promise<T> {
  return options.task();
}
