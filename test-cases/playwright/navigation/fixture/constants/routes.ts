export const HELP = '/help';
export const ROUTES = {
  pricing: '/pricing',
  team: '/team',
  member: (id: string) => `/team/${id}`,
} as const;
export enum Area {
  Search = '/search',
}
