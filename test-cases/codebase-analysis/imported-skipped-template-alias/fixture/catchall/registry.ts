export const loadPlugin = (name: string) => import(`/plugins/${name}.js`);
