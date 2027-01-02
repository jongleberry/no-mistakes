export const openLane = label => createChannel(label)
export const make = ({ queue, name }) => data => queue.add(name, data)
