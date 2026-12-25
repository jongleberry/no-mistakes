resource "aws_cloudfront_response_headers_policy" "site" {
  name = "site"
  custom_headers_config {
    items {
      header   = "Content-Security-Policy-Report-Only"
      override = true
      value    = var.next_policy
    }
  }
  security_headers_config {
    content_security_policy {
      override                = true
      content_security_policy = "default-src 'self'; img-src https://cdn.example.com"
    }
  }
}
