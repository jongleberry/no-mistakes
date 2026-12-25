<?php
header("Content-Security-Policy-Report-Only: default-src 'self'; img-src 'self'");
header("Content-Security-Policy: default-src 'self'; script-src 'sha256-RFWPLDbv2BY+rCkDzsE+0fr8ylGr2R2faWMhq4lfEQc='; img-src https://cdn.example.com");
header('Content-Security-Policy: default-src \'self\'; img-src https://cdn.example.com');
