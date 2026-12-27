export function requireParcel(value: unknown) {
  if (!value) throw new Error()
}

export function replaceParcel(value: any) {
  if (!value) throw new Error()
  value.query = null
}

let held: unknown
export function keepParcel(value: unknown) {
  if (!value) throw new Error()
  held = value
}

export function localShadow(Error: any) {
  if (Error) throw new Error()
}
