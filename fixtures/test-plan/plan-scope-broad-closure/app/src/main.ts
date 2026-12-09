import { helper } from './helper';
import { shared } from '../../shared/dep';

export function main(value: number): number {
  return helper(value) + shared;
}
