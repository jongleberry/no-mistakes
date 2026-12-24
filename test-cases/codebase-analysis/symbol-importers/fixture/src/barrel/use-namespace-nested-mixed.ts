import { pricing } from './namespace';
import { shop } from './namespace-nested';
export const ten = () => {
  const { tax } = pricing;
  return tax(10) + shop.pricing.price(10);
};
