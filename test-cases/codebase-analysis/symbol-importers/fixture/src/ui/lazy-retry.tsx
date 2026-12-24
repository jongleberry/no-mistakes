import { lazyWithRetry } from './retry';
const PriceTag = lazyWithRetry(() => import('./price-tag'));
export const RetryPage = () => <PriceTag />;
