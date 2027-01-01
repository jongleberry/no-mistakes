const tags = new Set()
export const register = value => tags.add(value)
export const count = () => tags.size
