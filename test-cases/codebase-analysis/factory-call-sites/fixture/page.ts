import { button as paint, other } from './index';

export const large = paint(2);
export const separate = other(3);
export function shadow(paint: () => string) {
  return paint();
}
export const bound = paint.bind(null, 1);
