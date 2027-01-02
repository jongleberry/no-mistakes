export function Glyph() { return <svg viewBox="0 0 1 1"><g><circle r="1" /></g></svg>; }
export const Plain = ({ children: body }) => <section><>{body}</></section>;
export function Toggle() { return <button type="button">Toggle</button>; }
export default function Caption(props) { return <Plain>{props.children}</Plain>; }
export let Changed = () => <span />;
Changed = Toggle;
export type { Glyph as TypeOnly };
