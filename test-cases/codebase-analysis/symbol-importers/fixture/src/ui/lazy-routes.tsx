import { lazy } from 'react';
export const routes = [{ path: '/', component: lazy(async () => await import('./price-tag')) }];
