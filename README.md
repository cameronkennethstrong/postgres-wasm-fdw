# Bill.com Wasm FDW (MVP Scaffold)

Custom WebAssembly FDW scaffold for integrating Bill.com vendor data into Supabase using `wrappers`.

This repository is based on the `supabase-community/postgres-wasm-fdw` template and adapted for a Bill.com-focused build path.

## MVP scope

- HTTP-based read-only FDW scan path
- Server-level auth option (`auth_token`)
- Table-level endpoint option (`endpoint`) for remote object selection
- Flexible response parsing from JSON array/object envelopes (`data`, `results`, `vendors`)

## Current status

- Scaffold implemented on branch: `billcom-mvp`
- Not yet production-ready for Bill.com API specifics (OAuth flow, pagination semantics, schema-specific transforms)

## Build

See the Wasm wrapper dev guide: https://fdw.dev/guides/create-wasm-wrapper/

Typical local workflow is:

1. Build Wasm component from this crate.
2. Publish package artifact.
3. Install package in Supabase Wrappers and create foreign server/tables in a private schema.

## Planned next steps

1. Add Bill.com auth flow handling (likely OAuth token lifecycle via Vault-backed helper function).
2. Implement endpoint-specific row mapping for `vendors`.
3. Add pagination and retry/backoff strategy.
4. Add deterministic column coercion and error telemetry.
