export const loadChartUnderCatchAll = (chart: string) => import(`@nivo/${chart}`);
export const loadPluginUnderCatchAll = (name: string) => require(`eslint-plugin-${name}`);
export const loadRootPlugin = (name: string) => import(`/plugins/${name}.js`);
