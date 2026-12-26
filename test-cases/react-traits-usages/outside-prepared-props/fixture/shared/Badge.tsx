export interface BadgeProps {
  label: string;
}

export type BadgeTone = "info" | "warn";

export function Badge({ label }: BadgeProps) {
  return <span>{label}</span>;
}
