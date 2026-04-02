#!/bin/bash

curl -v -X POST \
    -H "Authorization: Bearer AUTH_KEY" \
    -H "Content-Type: application/octet-stream" \
    --data-binary @test.png http://127.0.0.1:8080/ -o matted.png
