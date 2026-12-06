import './config.mts';
import type { Config } from './config.mts';
import DefaultCfg, * as AllCfg from './config.mts';
import { type TypeOnly, LIMITS as _unused } from './config.mts';

const x = AllCfg['LIMITS'] as { pageSize: number };
const y = (DefaultCfg.nested!).max satisfies number;
;
declare const ambient: number;
const stop = x.pageSize + y;
export class Helper {}
export function proofAfter(): number {
  switch (stop) {
    case 1:
      return 1;
  }
  return 0;
}
