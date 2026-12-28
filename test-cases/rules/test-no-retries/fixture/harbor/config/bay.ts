import { build, register } from "harbor-tools";

export const fog = () => build({});
export const tide = () => ({ test: { retry: 3 } });
export const calm = () => ({ test: { retry: 0 } });
export const inland = () => ({ test: { retry: 7 } });

export const pier = () => ({ retries: 2 });
register(pier);

const jetty = () => ({ retries: 4 });
register(jetty);
export { jetty as dock };

export let inlet = () => ({ retries: 6 });
inlet = () => ({ retries: 0 });
