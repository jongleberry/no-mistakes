declare function dynamicInclude(): string[];
export default {
  title: "Dynamic",
  excludeStories: ["helper"],
  includeStories: dynamicInclude(),
};
export const Basic = {};
export const helper = 1;
