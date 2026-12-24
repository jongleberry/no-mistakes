import { getSelector } from './selectors';

const LATER = 'later';
const MAP = { one: 'map-one', two: 'map-two' };
const ALIASED = MAP;
export { LATER, MAP as renamed, ALIASED, getSelector };

export let fallback = 'fallback';
export let replaced = 'replaced';
replaced = window.name;

export const mutated = { key: 'mutated', other: 'kept' };
mutated.key = window.name;

export const overridden = { key: 'overridden', ...window.extra };
export const helper = () => 'helper-return';
export async function deferred() {
  return 'async-return';
}
export const nothing = window.name;
export default MAP;
