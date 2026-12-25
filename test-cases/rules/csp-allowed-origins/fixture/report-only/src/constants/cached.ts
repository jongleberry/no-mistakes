import { CACHE_KEY } from "./names";

const cache = new Map<string, string>();

export const policy = "default-src 'self'; img-src https://cdn.example.com";

cache.set(CACHE_KEY, policy);
