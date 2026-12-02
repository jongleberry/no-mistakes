import {
  alpha,
  beta,
} from './dep';

export function run(x: number): number {
  return alpha(x) + beta(x);
}
