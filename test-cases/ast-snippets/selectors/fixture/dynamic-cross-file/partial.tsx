import { CONST_SELECTOR, getSelector, missing } from './selectors';

const orMissing = (on: boolean) => (on ? missing() : 'or-missing');
const orConst = (on: boolean) => (on ? CONST_SELECTOR : 'or-const');
const forwards = (on: boolean) => getSelector(on);

export function Partial({ on }) {
  return (
    <>
      <button data-pw={orMissing(on)} />
      <button data-pw={orConst(on)} />
      <button data-pw={forwards(on)} />
    </>
  );
}
