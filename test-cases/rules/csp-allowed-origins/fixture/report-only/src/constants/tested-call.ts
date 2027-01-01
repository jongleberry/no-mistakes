const policy = "img-src https://next.example.com";
if (send(policy)) log();
headers.set("Content-Security-Policy-Report-Only", policy);
headers.set("Content-Security-Policy", "img-src https://cdn.example.com");
