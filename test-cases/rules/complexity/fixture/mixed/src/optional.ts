interface Holder {
  nested?: {
    list?: string[];
    run?: () => string;
  };
}

export function readChain(holder?: Holder): string | undefined {
  return holder?.nested?.list?.[0];
}
