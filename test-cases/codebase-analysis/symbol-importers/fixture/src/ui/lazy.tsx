import { lazy } from 'react';
const PriceTag = lazy(() => import('./price-tag'));
export const LazyPage = () => <PriceTag />;
