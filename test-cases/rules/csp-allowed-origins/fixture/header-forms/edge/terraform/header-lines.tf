resource "google_compute_backend_service" "site" {
  name = "site"
  custom_response_headers = [
    "Content-Security-Policy-Report-Only: default-src 'self'; script-src 'sha256-RFWPLDbv2BY+rCkDzsE+0fr8ylGr2R2faWMhq4lfEQc='; img-src 'self'",
    "Content-Security-Policy: default-src 'self'; script-src 'sha256-RFWPLDbv2BY+rCkDzsE+0fr8ylGr2R2faWMhq4lfEQc='; img-src https://cdn.example.com",
    "X-Frame-Options: DENY",
  ]
}
