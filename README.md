# Custom JSON Query Builder

Web-based visual query schema builder with real-time validation and Kibana/CLS operator parity.
Built in Rust/WASM with Dioxus.

---

## Prerequisites — Run Once

| Tool | Install |
|---|---|
| Rust | [rustup.rs](https://rustup.rs) |
| WASM target | `rustup target add wasm32-unknown-unknown` |
| Dioxus CLI | `cargo install dioxus-cli --version "=0.7.9" --locked` |

---

## Local Dev

```bash
dx serve
```
Open **http://localhost:8080**

---

## Container (Podman / Docker)

### Build
```bash
podman build -t json-query-builder .
```

### Run
```bash
podman run -d --name query-builder -p 8080:8080 --read-only json-query-builder
```
Open **http://localhost:8080**

### Stop
```bash
podman stop query-builder && podman rm query-builder
```

### Clean Intermediate Build Cache / Dangling Images
```bash
podman image prune -f
```

*Replace `podman` with `docker` if needed.*

---

## How It Works

- **Type a field name** → controls appear
- **Clear a field name** → row auto-removes
- **Array / Dictionary** → nested child rows appear indented
- **Duplicate fields at same level** → validation error
- **Generate Query** → downloads clean JSON (no empty rows)
- **Import Query** → loads and validates `.json` file

## Field Types

`String` · `Keyword` · `Number` · `Boolean` · `Date` · `IP` · `GeoPoint` · `Null` · `Array` · `Dictionary`

## Operators

`equals` · `not equals` · `contains` · `does not contain` · `starts with` · `ends with` · `exists` · `does not exist` · `greater than` · `less than` · `>=` · `<=` · `in` · `not in` · `regex` · `wildcard` · `range`

## TODO

- Fix when running as container electron doesn't load CSS file
- Switch first step to slim image
- Add validation per picked type so no value type number equals string value
- Rewrite with BUN
