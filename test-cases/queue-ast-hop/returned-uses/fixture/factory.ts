export const sender = ({ queue, name }) => data => queue.add(name, data)
