export interface TagProps {
  label: string;
}

export function Tag({ label }: TagProps) {
  return <b>{label}</i>;
}
