using Acme.Api;

var tunnel = new Tunnel(new DeviceHub());
await tunnel.PingAsync();
