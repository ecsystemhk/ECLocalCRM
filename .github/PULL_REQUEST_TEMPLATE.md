## Summary

<!-- Briefly describe what this PR changes and why. -->

## Related Issue

<!-- Fixes #(issue) -->

## Checklist

- [ ] `cargo test -p ec-core` passes
- [ ] `cargo check --workspace` passes
- [ ] `npm run build` and `node tests/i18n-parity.mjs` pass (if frontend was modified)
- [ ] All new UI strings are added to both `en` and `zh-HK` locale files (no hardcoded text)
- [ ] Changes are 100% generic (no company-specific or client-specific hardcoding)
- [ ] Any SQLite schema changes include an idempotent migration and `REVXXX` entry in `db.rs`
