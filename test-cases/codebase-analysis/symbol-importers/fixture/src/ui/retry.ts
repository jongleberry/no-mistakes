import { lazy, type ComponentType } from 'react';
type Load = () => Promise<{ default: ComponentType }>;
export const lazyWithRetry = (load: Load) => lazy(() => load().catch(load));
