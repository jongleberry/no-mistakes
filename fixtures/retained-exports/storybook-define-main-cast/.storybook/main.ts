declare function defineMain<T>(cfg: T): T;
export default defineMain({ stories: ["../src/**/*.stories.ts"] } satisfies { stories: string[] });
