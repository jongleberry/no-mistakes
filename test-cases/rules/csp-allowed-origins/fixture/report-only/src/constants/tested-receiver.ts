const policy = "img-src https://next.example.com";
if (policy.includes("x")) headers.set("Content-Security-Policy-Report-Only", policy);
headers.set("Content-Security-Policy", "img-src https://cdn.example.com");
