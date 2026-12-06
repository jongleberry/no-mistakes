export interface WrongProps {
  label: string;
}

export function Button(props: WrongProps) {
  return <button>{props.label}</button>;
}
