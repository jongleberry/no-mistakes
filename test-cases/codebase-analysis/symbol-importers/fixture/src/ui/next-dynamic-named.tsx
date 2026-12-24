import dynamic from 'next/dynamic';
const PriceBadge = dynamic(() => import('./price-tag').then((m) => m.PriceBadge));
export const DynamicBadgePage = () => <PriceBadge />;
