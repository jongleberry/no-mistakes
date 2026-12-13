export function open(require: (path: string) => string) {
  return require('./banner.cjs');
}
