import * as all from './keys';
import { chosen, HIDDEN, IDS, KEY, KEYS, ONLY, others, picked } from './keys';

const MAP = { save: 'map-save', drop: 'map-drop' };
const NAMES = { first: 'save' };
const LOOP = LOOP, SPREAD = { save: 'spread-save', ...window.extra };
let moved = 'save';
moved = 'drop';
const STEPS = { 1: 'step-1', 2: 'step-2' };
STEPS[2] = window.name;
const { save, form: { inner }, ['drop']: quoted, drop = 'default' } = MAP;

export function Keys({ kind, names }) {
  const { save: far } = IDS;
  return (
    <>
      <button data-pw={MAP['save' as const]} />
      <button data-pw={IDS[('drop')]} />
      <button data-pw={MAP[KEY]} />
      <button data-pw={MAP[KEYS.first]} />
      <button data-pw={MAP[all.KEY]} />
      <button data-pw={IDS[KEY]} />
      <button data-pw={ONLY[KEY]} />
      <button data-pw={MAP[NAMES.first]} />
      <button data-pw={MAP[kind]} />
      <button data-pw={MAP[names.first]} />
      <button data-pw={MAP[names.deep.first]} />
      <button data-pw={MAP[LOOP]} />
      <button data-pw={MAP[moved]} />
      <button data-pw={MAP[missing]} />
      <button data-pw={MAP[save]} />
      <button data-pw={STEPS[kind]} />
      <button data-pw={STEPS[1]} />
      <button data-pw={save} />
      <button data-pw={quoted} />
      <button data-pw={far} />
      <button data-pw={picked} />
      <button data-pw={chosen} />
      <button data-pw={inner} />
      <button data-pw={others} />
      <button data-pw={HIDDEN['save']} />
      <button data-pw={SPREAD['save']} />
      <button data-pw={HIDDEN.save} />
    </>
  );
}
