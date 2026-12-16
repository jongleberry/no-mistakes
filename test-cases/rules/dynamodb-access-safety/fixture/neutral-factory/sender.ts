import client, { command as request } from "./provider";
client().send(request());

import { channel, message } from "./events";
export function notify(client, request) {
  client().send(request());
}
export function notifyReceiver(client) {
  client().send(message());
}
export function notifyArgument(request) {
  channel().send(request());
}
