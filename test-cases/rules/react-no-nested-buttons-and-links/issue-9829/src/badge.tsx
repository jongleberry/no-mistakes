export const badge = <a href="/account"><img src="badge.png" alt="Account" /></a>
export const nested = <a href="/account"><button>Account</button></a>
export const unknown = (props: object) => <button><img {...props} /></button>
