export const makeProject = (name: string) => ({ test: { name, retry: 2 } });
export const buildBrowser = (name: string) => ({ name, retries: 2 });
