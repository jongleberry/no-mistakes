export const helper = 1;
export type MainMeta = { name: string };
export default {
  framework: "@storybook/vue3-vite",
  stories: [
    "../src/**/*.stories.ts",
    { directory: "../components", files: "**/*.stories.@(ts|tsx)" },
    "../cards",
  ],
};
