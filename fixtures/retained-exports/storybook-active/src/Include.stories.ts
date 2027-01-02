const included = ["Primary"];
const meta = { title: "Include", includeStories: included } as const;
const alias = meta;
export { alias as default };
const primaryStory = { args: { label: "Go" } };
export { primaryStory as Primary };
export const mockData = { label: "Mock" };
