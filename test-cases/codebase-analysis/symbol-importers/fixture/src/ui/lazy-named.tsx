import { lazy } from 'react';
const PriceBadge = lazy(() => import('./price-tag').then((m) => ({ default: m.PriceBadge })));
export const LazyBadgePage = () => <PriceBadge />;
