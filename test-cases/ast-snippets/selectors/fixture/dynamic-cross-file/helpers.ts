export const tone = (on: boolean) => (on ? 'tone-on' : 'tone-off');
export const alias = tone;
export { tone as renamed };
export default tone;
export const dim = () => tone(false);
const PANES = { a: 'pane-a', b: 'pane-b' };
export const pane = (key: 'a' | 'b') => PANES[key];
