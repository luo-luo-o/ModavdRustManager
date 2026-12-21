# ModAVD CLI protocol 2 fixtures

These are sample CLI responses, not emulator boot logs. No real user instance, credential or private ADB port discovery was used.

**Provenance.** The Windows [ModAVD 0.55.1 bundle](https://github.com/ModAVD/ModAVD/releases/tag/v0.55.1) ships the [ModAVDManager 1.0.0 CLI](https://github.com/ModAVD/ModAVDManager/releases/tag/v1.0.0). These samples were captured using that release's standalone Linux x64 CLI, archive SHA-256 `c60831b0309e1510d013614654d68386e6b258d26332f716f8f674f545b409d9`. The [CLI envelope](https://github.com/ModAVD/ModAVDManager/blob/v1.0.0/internal/cli/cli.go) and [instance wire types](https://github.com/ModAVD/ModAVDManager/blob/v1.0.0/internal/emu/types.go) are shared; platform capabilities and host diagnostics are not identical on Windows. The CLI version identifies the **manager**, not a root's installed bundle.

| Fixture | Input and expected behavior |
| --- | --- |
| version.json | `--json version`: exit 0, protocol 2. |
| list-empty.json | `--root ROOT --json list`: empty temporary root, exit 0; instances is an array nested under data. |
| list-offline.json | Same command on a fabricated, offline Next instance, index 2. No SDK binaries or system image installed. |
| check-not-ready.json | `check` on an empty root, exit 0; the envelope is OK but data.ready is false. Individual ok may be null for unsupported probes. |
| not-found.json | `set 8 --title …` targeting an absent index in the fixture root; exit 3, no mutation. |
| busy.json | `set 2 --title …` while a separate file handle held the disposable instance's config lock; exit 5, no mutation. error.advice is absent, details.reason = locked. |
| list-mixed.json | **Synthetic** copy of the real offline list, extended with an online windowed row, a creating row with both running and booted true, a create_failed row, and a future unknown busy value. These states were not observed by booting a guest. |

For captures, machine paths were replaced with `/example/ModAVD`, and JSON was serialized to UTF-8 without changing the object keys. Instance titles and identifiers are fictional. The Linux capabilities in these files must not become defaults for Windows.

## Reproducible acceptance checks without a hypervisor

1. Run the Rust test suite. Test empty/mixed lists, optional fields, extra fields, a failed envelope and nonzero process status. Keep stderr progress separate from the stdout JSON.
2. Select an explicit fake root and CLI. Record argv for a root and title containing spaces; each value must be a single argument. Confirm cancel issues no modifying command. This release deliberately has no Delete action: instance numbers can be reused, so no UI path may issue a delete command.
3. Test background completion, repeated clicks, failed operations, unknown busy status, missing executable and invalid/non-JSON output. The UI must not report a successful mutation for these results.
4. With the **official** standalone CLI and a fresh root containing `mas-avd.json` set to `{}`, plus empty `avd` and `sdk` directories, run version/list/check. No Android image is required. Expect version protocol 2, an empty list, and checks explaining missing components. This is not a real Android boot, APK install, rendering, or shutdown test.
