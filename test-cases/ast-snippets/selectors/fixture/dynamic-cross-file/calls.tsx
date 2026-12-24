import byDefault, { alias, dim, pane, renamed, tone } from './helpers';

const wrapped = () => tone(true);
const local = tone;

export function Calls({ on }) {
  return (
    <>
      <button data-pw={tone(true)} />
      <button data-pw={alias(true)} />
      <button data-pw={renamed(true)} />
      <button data-pw={byDefault(true)} />
      <button data-pw={local(true)} />
      <button data-pw={tone(on)} />
      <button data-pw={wrapped()} />
      <button data-pw={dim()} />
      <button data-pw={pane('a')} />
      <button data-pw={pane(`a`)} />
    </>
  );
}
