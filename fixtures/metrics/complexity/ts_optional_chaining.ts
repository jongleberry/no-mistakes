interface User {
  profile?: {
    address?: {
      city?: string;
    };
  };
}

export function readNested(user?: User): string {
  return user?.profile?.address?.city ?? "unknown";
}

export function callOptional(cb?: (n: number | undefined) => number, arr?: number[]): number | undefined {
  return cb?.(arr?.[0]);
}
