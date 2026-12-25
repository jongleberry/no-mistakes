export const loadPost = (slug: string) => import(`@/content/${slug}.mdx`);
export const loadLocale = (lang: string) => import(`@/locales/${lang}.po`);
export const loadChart = (chart: string) => import(`@nivo/${chart}`);
export const loadEslintPlugin = (name: string) => require(`eslint-plugin-${name}`);
export const loadBabelPlugin = (name: string) => require(`@babel/plugin-${name}`);
export const loadPluginUrl = (name: string) => import(`/plugins/${name}.js`);

export const rawSources = import.meta.glob("./*.tsx", {
  query: "?raw",
  import: "default",
  eager: true,
});
export const urlSources = import.meta.glob("./*.tsx", {
  query: "?url",
  import: "default",
});
export const asRawSources = import.meta.glob("./*.tsx", {
  as: "raw",
  eager: true,
});
export const rawAll = import.meta.glob("**/*.tsx", { query: "?raw" });
