import { tax } from '../price';
import { pricing } from './namespace';
export const gross = (cents: number) => {
  const { price } = pricing;
  return price(cents) + tax(cents);
};
