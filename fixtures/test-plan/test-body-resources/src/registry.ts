type Loader = { load: () => string } | (() => string) | undefined;

export const loaders: Loader[] = [];

export function register(loader: Loader) {
  loaders.push(loader);
}

export function registerAll(entries: Loader[]) {
  loaders.push(...entries);
}
