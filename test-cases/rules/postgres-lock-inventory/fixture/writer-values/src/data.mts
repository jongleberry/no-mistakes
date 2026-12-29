export function getIdentity(id, live, context) {
  return { id, kind: live ? context.active : context.archive }
}

export function observe(value) { return Boolean(value) }
export async function getIntentOwner(input) { return input.key }
export async function getCustomer(id) { return { metadata: { userId: id } } }

export async function getRecord(id) {
  return { owner: { id }, live: true }
}
