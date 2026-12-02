import {
  // Runtime import comment only.
  alpha,
  beta,
} from './dep';

export function run(x: number): number {
  /* Block comment
     inside function body */

  return alpha(x) + beta(x);
}
