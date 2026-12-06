export interface LinkedProps {
  label: string;
}

export function Button(props: LinkedProps) {
  return <button>{props.label}</button>;
}
