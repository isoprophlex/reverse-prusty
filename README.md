# Rust Reverse Proxy / API Gateway

A Reverse Proxy / API Gateway written in Rust using Hyper + Tokio, focused on correctness, concurrency, and incremental design, without heavy frameworks or hidden magic.

This project is built step by step, adding complexity only when the foundation is solid.

## Project Goals

Build a real-world API Gateway capable of:

- Routing requests by Host + Path prefix

- Load balancing across multiple backends

- Handling timeouts, retries, and failures

- Supporting external configuration with hot reload

- Maintaining a predictable and high-performance design

Out of scope by design:

- No opinionated frameworks

- No opaque macros

- No hidden runtime behavior

## Technology Stack

- Rust

- Tokio (async runtime)

- Hyper 0.14

- Lock-free concurrency using Arc and AtomicUsize

- Simple stdout logging (planned migration to tracing)

## Current Project Status

### Phase 1 — Basic Proxy (COMPLETED)

- HTTP server implemented with Hyper

- Request forwarding to a backend

- Correct header forwarding

- Critical Host header fix

- Proper error handling (502 Bad Gateway)

- Request/response logging

### Phase 2 — Routing and Load Balancing
#### Step 1 — Router (COMPLETED)

Routing based on:

- Host HTTP header

- path_prefix

- Route order matters

- Returns 404
- No route found when unmatched

- Clear logging:
```
[IN] GET api.local/auth/login
[OUT] -> http://127.0.0.1:9090/auth/login
```
#### Step 2 — Multiple Backends + Round-Robin (COMPLETED)

- A single route can have multiple backends

- Requests are distributed using round-robin

- Lock-free implementation

- Shared AtomicUsize per route via Arc

- Correct under concurrency

- No Mutex

- No race conditions

Example:

/auth -> [9090, 9091]
/     -> [8080, 8081]

### Key Design Decisions
- Round-Robin Load Balancing

- Implemented using AtomicUsize::fetch_add

- Ordering::Relaxed is sufficient

- Counters are shared, not cloned

- Each route has its own independent cursor

### Concurrency Model

- Router is cheap to clone (Arc)

- Hyper Client is reusable and thread-safe

- Each request is fully independent

### Logging Strategy

- Explicit logging, no frameworks

- Easily migratable to tracing

- Errors are never swallowed

### Local Testing
Start dummy backends
```
python3 -m http.server 8080
python3 -m http.server 8081
```

Run the gateway
```
cargo run
Send requests
curl -H "Host: api.local" http://localhost:3080/
```

Verify in logs that backends alternate.

### Project Structure
src/

└── main.rs    # Entire gateway implementation (monolithic for now)

Module separation will be done only after the design stabilizes.

## Not Implemented Yet

The following features are intentionally not implemented yet:

- Timeouts

- Retries

- Circuit breakers

- External configuration

- Hot reload

- TLS

- HTTP/2 tuning

- Advanced observability

## Roadmap
### Phase 2 — Step 3

Timeouts and retries:

- Per-request timeout

- Retry on alternative backend

- Retry limits

- Simple backoff strategy

### Phase 2 — Step 4

External configuration with hot reload:

- TOML or YAML config

- File watcher

- Atomic router swap

- No process restart
