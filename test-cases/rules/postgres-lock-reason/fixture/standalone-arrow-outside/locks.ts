declare function takeLock(id: number): void;

export const handlers = [
  (id: number) => takeLock(id), // lock-reason: prevents: duplicate claims; writer: worker retry
  (id: number) => takeLock(id),
];
export const repo = {
  // lock-reason: prevents: duplicate claims; writer: worker retry
  reserve: (id: number) => takeLock(id),
};
export const first = (id: number) => takeLock(id), other = 0; // lock-reason: prevents: duplicate claims; writer: worker retry
export class Queue {
  reserve = (id: number) => takeLock(id); // lock-reason: prevents: duplicate claims; writer: worker retry
}
export let reserve: (id: number) => void;
reserve = (id: number) => takeLock(id); // lock-reason: prevents: duplicate claims; writer: worker retry
export function createHandler() {
  return (id: number) => takeLock(id); // lock-reason: prevents: duplicate claims; writer: worker retry
}

export const overlapping = [
  () => takeLock(
    1), () => takeLock(2), // lock-reason: prevents: duplicate claims; writer: worker retry
];
declare const ids: number[];
declare function normalize(id: number): number;
export const batch = () => takeLock(ids.map(id => normalize(id))[0]); // lock-reason: prevents: duplicate claims; writer: worker retry
