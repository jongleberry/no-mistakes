export function installOverride() {
  Promise.resolve = () => null;
}
