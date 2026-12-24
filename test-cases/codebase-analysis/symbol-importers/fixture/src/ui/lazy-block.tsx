import { lazy } from 'react';
const PriceTag = lazy(() => {
  return import('./price-tag');
});
export const LazyBlockPage = () => <PriceTag />;
