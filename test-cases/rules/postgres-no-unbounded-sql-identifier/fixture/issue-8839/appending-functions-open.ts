// The twin of `appending-functions.ts`: the last function writes an open value,
// so both queries are reported.
import { query } from '@example/db';
import { part } from './parts';

let prefix = 'users';

export function readBefore() {
  return query(`SELECT id FROM ${prefix}`);
}

export function step0() {
  prefix = prefix + part(0);
}
export function step1() {
  prefix = prefix + part(1);
}
export function step2() {
  prefix = prefix + part(2);
}
export function step3() {
  prefix = prefix + part(3);
}
export function step4() {
  prefix = prefix + part(4);
}
export function step5() {
  prefix = prefix + part(5);
}
export function step6() {
  prefix = prefix + part(6);
}
export function step7() {
  prefix = prefix + part(7);
}
export function step8() {
  prefix = prefix + part(8);
}
export function step9() {
  prefix = prefix + part(9);
}
export function step10() {
  prefix = prefix + part(10);
}
export function step11() {
  prefix = prefix + part(11);
}
export function step12() {
  prefix = prefix + part(12);
}
export function step13() {
  prefix = prefix + part(13);
}
export function step14() {
  prefix = prefix + part(14);
}
export function step15() {
  prefix = prefix + part(15);
}
export function step16() {
  prefix = prefix + part(16);
}
export function step17() {
  prefix = prefix + part(17);
}
export function step18() {
  prefix = prefix + part(18);
}
export function step19() {
  prefix = prefix + part(19);
}
export function step20() {
  prefix = prefix + part(20);
}
export function step21() {
  prefix = prefix + part(21);
}
export function step22() {
  prefix = prefix + part(22);
}
export function step23() {
  prefix = prefix + part(23);
}
export function open(options: { table: string }) {
  prefix = options.table;
}

export function readAfter() {
  return query(`SELECT id FROM ${prefix}`);
}
