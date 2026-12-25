export function format(value: Date): string;
export function format(value: string): string;
export function format(value: Date | string): string {
  return new Date(value).toISOString();
}
