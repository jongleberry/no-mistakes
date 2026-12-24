import dynamic from 'next/dynamic';
const PriceTag = dynamic(() => import('./price-tag'), { ssr: false });
export const DynamicPage = () => <PriceTag />;
