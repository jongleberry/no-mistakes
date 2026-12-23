declare const require: (id: string) => unknown;

export function load(name: string) {
  return require(name);
}
