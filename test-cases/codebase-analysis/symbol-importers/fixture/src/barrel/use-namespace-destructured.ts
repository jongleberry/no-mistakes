import { pricing } from './namespace';
export const seven = () => {
  const { price } = pricing;
  return price(7);
};
