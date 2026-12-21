# Honey Penguin (prototype)

A low-interaction HTTP sensor for local, controlled testing. It serves only a
static placeholder and `/healthz`; it does not provide a shell, authenticate
users, inspect request bodies, relay traffic, or make outbound connections.

## Run locally

```sh
cargo run --manifest-path honey-penguin/Cargo.toml
```

By default the listener binds only to `127.0.0.1:8080`. `HONEY_PENGUIN_PORT`
changes the port, and `HONEY_PENGUIN_LOG` changes the JSONL event file path.
The listener intentionally has no option to bind a public interface. Do not
expose it through a proxy, port-forward, or firewall rule; this prototype has
not been hardened for hostile network deployment.

The JSONL log records only coarse method/path classes, response status, and a
Unix timestamp. It intentionally omits request targets, headers, bodies, and
peer addresses to avoid retaining credentials or personal data. On Unix, a
new log file is created with mode `0600`; each event is synchronously appended.
The log is capped at 16 MiB; reaching the limit stops the sensor rather than
silently discarding events.
This reduces accidental disclosure and loss on process exit, but is **not**
cryptographic tamper evidence. Protect the log directory and use a separately
managed append-only or signed collection system before relying on logs for
incident response.

The `signals` array contains coarse, heuristic observations: `malformed`,
`sensitive_path_probe` (requests for `/admin`, `/.env`, or `/wp-login.php`),
`path_traversal` (a `..` path segment after one percent-decoding pass), and
`high_rate`. The rate signal means at least 10 non-`/healthz` requests or
malformed connections across the **entire sensor** in the preceding 10 seconds;
it is not per client. State is bounded, in memory, and reset on restart.
Queries are not inspected, raw inputs are never included in signals, and these
heuristics can produce false positives and miss other attacks. They do not
change responses or block traffic.

## Validation

```sh
cargo test --manifest-path honey-penguin/Cargo.toml
```

This prototype is a starting point for local development, not a production
honeypot or an automated defense system. Do not feed its events directly into
blocking policies without review and approval.
