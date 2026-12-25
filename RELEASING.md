# Releasing

A tag such as `v0.1.1` on `main` publishes that version to crates.io. A published version cannot be replaced or deleted.

1. In a pull request, set the new version in `Cargo.toml`, run `cargo check` to update `Cargo.lock`, and name the version and date in `CHANGELOG.md`.
2. After the merge, tag the commit on `main`:

   ```bash
   git tag -a v0.1.1 -m "opencde 0.1.1"
   git push origin v0.1.1
   ```

3. Check the "Release" workflow, then create a GitHub release from the tag.

## One-time setup

1. On GitHub, create the environment `release`. Add a required reviewer if a person should confirm every release.
2. On crates.io, open the settings of `opencde` and add a trusted publisher: GitHub, owner `Apibim-com`, repository `opencde-rs`, workflow `release.yml`, environment `release`.

No token is stored on GitHub.
