type Loader = (path: string) => Promise<{ caption(key: string): string }>;

export function load(require: Loader) {
  return require('./captions.ts');
}

export const nested = (require: Loader) => () => require(`./captions.ts`);
