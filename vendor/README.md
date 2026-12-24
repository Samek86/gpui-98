# vendor/gpui

A trimmed copy of the **gpui 0.3.0** crate (Zed Industries,
Apache-2.0, see `gpui/LICENSE-APACHE`), patched to add
`TextRenderingMode::Aliased` for gpui-98's `aliased-text` feature.

- Upstream: https://github.com/zed-industries/zed (crates.io `gpui`
  0.3.0, checksum
  `92c8921628e3982138048a3f759d156040a440ca299c99977a8472e4c311035c`)
- The complete local diff is `../patches/gpui-aliased-text.patch`
  (3 files: `src/platform.rs`, `src/text_system.rs`, `src/window.rs`).
  Nothing else was changed.
- Trimmed for size: `examples/` (except one test image referenced
  from `src/`), `benches/`, `tests/`, `docs/`, and `Cargo.lock` were
  dropped, so this copy's own test suite does not run. It is only
  ever built as a dependency, via the `[patch.crates-io]` entry in
  the repository root `Cargo.toml`.
- When upstream gpui gains an aliased text mode, delete this
  directory and the patch entry.
