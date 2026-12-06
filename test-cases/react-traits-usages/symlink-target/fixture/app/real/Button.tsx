export interface CorrectProps {
  label: string;
}

export function Button(props: CorrectProps) {
  return <button>{props.label}</button>;
}
