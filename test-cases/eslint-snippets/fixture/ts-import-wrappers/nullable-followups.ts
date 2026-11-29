const { ...api } = require("./data");
export async function viaRest(): Promise<Widget | null> {
  return api.getWidget("1");
}

let getWidget;
getWidget = require("./data").getWidget;
export async function overwritten(): Promise<Widget | null> {
  return getWidget("1");
}
getWidget = localRead;
