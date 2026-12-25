import { CONST_SELECTOR, getSelector, missing, selectorMap } from './selectors';

export function Mixed({ on }) {
  return (
    <>
      <button data-pw={on ? CONST_SELECTOR : 'local'} />
      <button data-pw={on ? CONST_SELECTOR : 'imported-const'} />
      <button data-pw={selectorMap.x} />
      <button data-pw={getSelector()} />
      <button data-pw={missing} />
    </>
  );
}
