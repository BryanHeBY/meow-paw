# macOS system proxy validation

The System Configuration adapter is compiled in macOS tests. The production
controls remain off by default; a developer-only `macos-proxy-preview` feature
enables the isolated acceptance build. Do not enable it in distributed builds
until genuine native activation and rollback have been verified.

Run `cargo +stable test --locked --lib system_proxy::macos_` on an Apple runner.
Those tests only read the effective Dynamic Store and check that a missing
authorization token is rejected before opening a preferences session. They do
not change active network settings, run privileged commands, or need an
administrator prompt. Portable fixtures test the exact compare-and-restore
policy using in-memory snapshots.

Before exposing the feature, complete these independent acceptance gates:

- Obtain Authorization Services consent only from an explicit enable/recovery
  interaction. No automatic proxy enable during application startup.
- Keep the persistent recovery journal private. A previous owner can be
  recovered only on explicit action, not by starting another Paw instance.
- Confirm the effective proxy matches the owned service and a fresh, verified
  Paw loopback listener; a saved preference is not evidence of active state.
- Exercise commit, deferred apply, rollback, and a change of primary network
  service in a disposable macOS test environment, with no personal device or
  network settings in scope.
