const catalog = {r:{table:'blue'},b:{table:'red'}} as const
export function reverse(k:'r'|'b'){return catalog[k]}
