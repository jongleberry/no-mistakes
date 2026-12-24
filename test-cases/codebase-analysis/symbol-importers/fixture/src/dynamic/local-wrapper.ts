const once = (load: () => Promise<object>) => load();
export const loadOnce = () => once(() => import('../price'));
