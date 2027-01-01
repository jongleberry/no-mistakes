locals {
  headers = {
    "Content-Security-Policy" = var.enabled ? var.csp : "img-src https://cdn.example.com"
  }
}
