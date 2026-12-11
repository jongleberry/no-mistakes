export let cleared: (() => Promise<void>) | undefined = async () => {};

export function reset() {
  cleared = undefined;
}
