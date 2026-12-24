import * as React from 'react';
const PriceTag = React.lazy(() => import('./price-tag'));
export const ReactLazyPage = () => <PriceTag />;
