# eko

Simple HTTP JSON echo server built with Axum. It accepts POST and PUT on any
path and responds with the JSON body plus request metadata.

## Run

```bash
cargo run
```

Set a custom bind address:

```bash
EKO_ADDR=0.0.0.0:3000 cargo run
```

## Example

```bash
curl -X POST "http://127.0.0.1:3000/echo?hello=world" \
  -H "Content-Type: application/json" \
  -H "X-Test: alpha" \
  -d '{"ok":true}'
```

Example response:

```json
{
  "method": "POST",
  "uri": "/echo?hello=world",
  "headers": {
    "content-type": "application/json",
    "x-test": "alpha"
  },
  "query": {
    "hello": "world"
  },
  "remote_addr": "127.0.0.1:54321",
  "body": {
    "ok": true
  }
}
```

## Notes

- Only POST and PUT are supported.
- JSON bodies are limited to 1 MB.
- Invalid JSON returns `400` with a small error payload.
