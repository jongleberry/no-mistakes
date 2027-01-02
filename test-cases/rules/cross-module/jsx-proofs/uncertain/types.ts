export interface Entry {
  caption: string | null;
  extra: unknown;
  children: string;
}
export type Palette = { code: number; pinned: boolean; size: "large" };
export type Alias = Entry;
export type Mixed = { caption: string | object };
export interface Duplicate { caption: string }
export interface Duplicate { extra: string }
