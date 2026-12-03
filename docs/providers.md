# Adding a data provider

Providers are where widget values come from (`time.*`, `system.*`, `weather.*`). A new provider
(music, calendar, network…) makes new placeholders available to every widget. They live in
`crates/nook-core/src/providers/`.

## The contract

```rust
pub trait Provider {
    /// Called about once a second. Write your values into `out`; keep it cheap.
    fn update(&mut self, out: &mut Values);
}
```

- **Cheap `update`.** It runs on the UI thread. Anything slow (network, disk, COM calls that can
  block) belongs on a background thread the provider owns, with `update` reading the latest result
  (see `weather.rs`: a `Mutex` + `Condvar`, and the thread stops when the provider is dropped).
- **Namespaced keys.** Everything a provider writes starts with its id: `music.title`, `music.artist`.
- **Escape text** that comes from outside with `template::escape`, since values are pasted into SVG.
- **Off unless needed.** Providers only run while an enabled widget lists them in `providers = [...]`.
- **No surprise network.** If it goes online, it must do nothing until the user opts in from the
  settings app, and the README's privacy section must say what is sent and where.

## Steps

1. Add `crates/nook-core/src/providers/<id>.rs` with a type implementing `Provider`.
2. Register it in `providers/mod.rs`: a line in `CATALOG` (id and one-line description) and a match arm in `create`.
3. Document its placeholders in `docs/widgets.md`.
4. Ship or update a widget in `widgets/` that uses it, so people can see it working.
