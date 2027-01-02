declare const visible: boolean;
const Badge = (props: object) => <span {...props} />;
const attrs = visible ? { title: "Draft" } : null;
export const panel = <>
  {attrs ? <Badge {...attrs} /> : null}
  {["Red", "Blue"].map(tone => <button>{tone}</button>)}
</>;
