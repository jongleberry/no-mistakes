import { vat } from './rates';

export const price = (net: number) => net * (1 + vat);
