header {
  key = "Content-Security-Policy"
  value = var.enabled ? var.csp : "img-src https://cdn.example.com"
}
