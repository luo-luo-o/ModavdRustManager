# FlutterUI parity validation

## Reference and scope

- Official design reference: [ModAVD-FlutterUI, `9beb92b682bfb4af3219762d76d3747e51fc7a7a`](https://github.com/ModAVD/ModAVD-FlutterUI/tree/9beb92b682bfb4af3219762d76d3747e51fc7a7a/ui/flutter). In the reference, this is the connected **Emulators → table mode** workspace, not an older web UI or the connection page. Source anchors: [shell](https://github.com/ModAVD/ModAVD-FlutterUI/blob/9beb92b682bfb4af3219762d76d3747e51fc7a7a/ui/flutter/lib/main.dart), [explorer](https://github.com/ModAVD/ModAVD-FlutterUI/blob/9beb92b682bfb4af3219762d76d3747e51fc7a7a/ui/flutter/lib/instances.dart), [table](https://github.com/ModAVD/ModAVD-FlutterUI/blob/9beb92b682bfb4af3219762d76d3747e51fc7a7a/ui/flutter/lib/features/instances/instance_table.dart), [inspector](https://github.com/ModAVD/ModAVD-FlutterUI/blob/9beb92b682bfb4af3219762d76d3747e51fc7a7a/ui/flutter/lib/features/instances/instance_information.dart), [colors](https://github.com/ModAVD/ModAVD-FlutterUI/blob/9beb92b682bfb4af3219762d76d3747e51fc7a7a/ui/flutter/lib/brand.dart).
- Published Rust baseline: [v0.1.0-beta.1, `7b81f45e264766471c2628a2692a6a3f2c2b6122`](https://github.com/luo-luo-o/ModavdRustManager/releases/tag/v0.1.0-beta.1). Baseline has a teal 184-point rail, KPI cards above the list, and details beneath it. Those are useful comparison landmarks, not parity goals.
- This is a visual and interaction baseline for the independent Rust manager, not a claim of integration with FlutterUI, access to upstream's full feature set, or reproduction of Windows effects such as Mica and DWM caption behavior.

## What to compare

| Region | Official reference | Rust acceptance |
| --- | --- | --- |
| First view | Standard WinUI-style shell, compact top title/search/command areas, table-first workspace; no KPI cards over the table. Command strip minimum height 48 logical px. | First frame shows the command strip, table headers and readable rows. Keep disconnected, connected-empty, and failed-refresh states distinct. Do not show sample rows. |
| Navigation | Left rail expands to 204 at window width ≥920, otherwise collapses to 48; below 590 navigation is available via an overlay. Selection uses a slim side accent, not a large dark panel. | Verify expanded and narrow states, active item, keyboard/pointer navigation and discoverable labels/tooltips. App routes that lack a working CLI implementation must not appear to operate on live instances. |
| Main table | Header 35 and row extent 46; Name and State always present. Remaining table content width gates ID ≥505, Engine ≥530, Resolution ≥630, RAM ≥770, vCPU ≥850, FPS ≥910. Sortable headers for ID, name, state and engine. | Rows and headers share x geometry. Order makes sense when columns disappear; keep stable instance IDs, locale-appropriate text, obvious selection, ellipsis/tooltip for long names, and real values or a placeholder for missing data. |
| Inspector | Right-side dock is 242 wide; can dock when window minus actual rail is ≥800. Follows selection and starts below the toolbar; compact states should not crowd the table. | At 1100 width, selected row and adjacent details/actions are both visible. At narrow dimensions, details remain reachable without losing the table, and reflect the row just selected. |
| Themes | Neutral WinUI canvas/surfaces; coral accent `#f07060`, ink `#b2402e` light / `#f58a7b` dark. | Light and dark each have distinct surface, border, selection, foreground and disabled colors. Do not claim native Mica/Windows contrast support from a software image. |
| English/Chinese | Same panel hierarchy and measurements; labels adapt to locale. | Verify glyphs, right edges of columns/control bars, state labels, and long names such as `长名称 模拟器 工作区`. Recheck dialog bounds at narrow size. Missing CJK font must not produce misleading previews. |

The reference starts at 1144 × 702; its Win32 frame constrains the minimum to 480 × 500. Compare both a wide 1100 × 780 workspace and a narrow target (740 × 580, plus the Rust app’s actual lower bound if different). Compare empty and disconnected layouts internally, using the same locale and theme. Use fixtures only in automated tests and never include fabricated instance rows in user-facing deliverables. Capture selected-instance parity only in the real Windows VM. Label software-rasterized egui frames *offscreen renders*, not native Windows screenshots.

## Regression gates

- `cargo fmt --all -- --check`; `cargo test --locked --all-targets`; Windows x64 MSVC package build in CI. Check ZIP’s adjacent hash, payload binary architecture, and version against the release tag before reporting a new package.
- The distributed UI must have no demo mode or sample rows, including on connection failure. A clean launch is disconnected when no real installation is discovered. The disconnected state cannot run instance commands. No Delete path.
- Use fabricated CLI fixtures for: matching and unsupported protocol; CLI `list` error / stale actions; refresh/cancel; changed target title, engine or lifecycle state before a supported command; long and Chinese paths/titles as one argument; failed/malformed result; no root on launch. Do not use real instances to test rejection paths.
- Closing the window during a mutation must be rejected until the command completes. A CLI failure is not a rollback guarantee; refresh once to show the observed state, do not silently retry any mutation. Clear status when switching installation roots.
- Dot Cloud cannot prove real Windows interactions. In VM-win11, separately test the downloaded package as an ordinary Windows user: launch/disconnected state, root folder picker, language/theme at Windows scaling, a protocol-2 disposable installation, and only then user-authorized real start/stop with real telemetry. Do not use the host desktop as a target.

## Evidence status

- Downloaded the public beta.1 ZIP and adjacent checksum. Verified ZIP SHA-256 `9b908e68f19d78ba7f8e482fe7d4af4c06bbd0fb695277146b86af78d0d33425`, archive integrity, and the enclosed PE32+ Windows GUI x64 executable against its payload checksum `ec4f12f38ee7cbc7b44dcebaa44c091b01da6c1c355aa283349ca0e4365d44ac`. The Windows executable was not run in Cloud.
- Official reference geometry above is source-derived. Cloud Xvfb could not establish its local listening socket, so that cloud run did not produce an official-app screenshot.
- Revised Rust wide/narrow and light/dark frames, regressions and Windows run are pending. Record each as a separate result rather than extrapolating from the source or package alone.
