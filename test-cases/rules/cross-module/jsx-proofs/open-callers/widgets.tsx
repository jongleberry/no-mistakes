import { Badge } from "paper-kit";
export function Banner({ title, ...rest }) {
  const text = title;
  return <Badge {...rest}>{text}</Badge>;
}
export function Seal(props) {
  const text = "Hi";
  return <Badge {...props}>{text}</Badge>;
}
export function Panel(props) {
  const text = "Hi";
  return <Badge {...props}>{text}</Badge>;
}
export function Row(props) {
  const text = "Hi";
  return <Badge {...props}>{text}</Badge>;
}
