export const makeProjects = () => [{ test: { name: "api", retry: 2 } }];
export const builtProjects = makeProjects();
export const staticProjects = [{ test: { name: "api", retry: 0 } }];
