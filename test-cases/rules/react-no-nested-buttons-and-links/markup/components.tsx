const Html = () => <span dangerouslySetInnerHTML={{ __html: label }} />;
const Icon = () => (
  <svg>
    <defs>
      <linearGradient id="fade"><stop offset="0%" /></linearGradient>
      <mask id="cut"><use href="#shape" /></mask>
    </defs>
    <text mask="url(#cut)" fill="url(#fade)"><tspan>Go</tspan></text>
  </svg>
);
function More() {
  useEffect(() => { logView(); }, []);
  if (hidden) { return null; }
  return <a href="/more">More</a>;
}
function Choice() {
  if (hidden) { return unknown; }
  else { const label = "Go"; return <button>{label}</button>; }
}
function Partial() {
  if (visible) return <button />;
  while (pending) return next();
}
export const page = (
  <>
    <button><Html /></button>
    <button><Icon /></button>
    <button><More /></button>
    <button><Choice /></button>
    <button><Partial /></button>
    <a href={url}><More /></a>
  </>
);
