import { pricing } from './namespace';
export const total = (cents: number) => {
  const { price } = pricing;
  return price(cents) + pricing.tax(cents);
};
export const onlyTax = (cents: number) => pricing.tax(cents);
