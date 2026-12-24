export const thenSale = () => import('@acme/pricing').then((pricing) => pricing.discount(1000));
