export const makeConfig = () => ({ test: { retry: 2 } });
export const shared = { test: { retry: 2 } };
export const testOptions = { retry: 2 };
export const sharedProjects = [{ test: { name: "api", retry: 2 } }];
export const reporters = ["dot"];
export const withDefaults = (config: object) => ({ test: { retry: 2 }, ...config });
