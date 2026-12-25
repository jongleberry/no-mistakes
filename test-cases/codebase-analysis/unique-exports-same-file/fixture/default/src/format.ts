export function format(value: Date): string;
export function format(value: number): string;
export function format(value: Date | number): string {
  return String(value);
}

export interface FormatOptions {
  locale: string;
}

export interface FormatOptions {
  timeZone?: string;
}
