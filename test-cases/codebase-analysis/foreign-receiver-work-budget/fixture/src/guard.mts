let receiver: { count: number };
function update() {
  receiver.count = 1;
  validate(receiver);
}
