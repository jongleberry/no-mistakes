declare function defineConfig<T>(cfg: T): T;
export default defineConfig({ stories: ["../alt/**/*.stories.ts"] } as const);
