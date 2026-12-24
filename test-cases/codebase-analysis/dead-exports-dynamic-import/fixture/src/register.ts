declare function register(flags: unknown): void;

export const start = async () => register(await import("./flags"));
