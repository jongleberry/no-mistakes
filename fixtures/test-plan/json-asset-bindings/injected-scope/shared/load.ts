export function load(require: (path: string) => Promise<{ caption(key: string): string }>) {
  return require('../catalog/captions');
}
