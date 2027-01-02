import { Badge } from "paper-kit";
function Tile({ caption, ...rest }) {
  const text = caption;
  return <Badge {...rest}>{text}</Badge>;
}
export { Tile as Item };
export function Tab(props) {
  const text = "Hi";
  return <Badge {...props}>{text}</Badge>;
}
export function Tray(props) {
  const text = "Hi";
  return <Badge {...props}>{text}</Badge>;
}
export let Bar = props => <Badge {...props} />;
Bar = other;
