# Configuration pane (Falcon Studio)

Status: **done**

## Original request

```
Ok Now I woudl like to add a configuration pane to the iced ux.  It should be
able to setup laser device level settings like print bed size.  g-code
header/footers.
```

## Design

Device-level configuration is modelled headlessly in `falcon_cam::studio` so it
can be unit tested without a display server, mirroring the existing `Bed` /
`PlacedSvg` split.

| Type / method | Responsibility |
|---|---|
| `DeviceConfig` | Bed width/height (mm) plus optional G-code header/footer text. |
| `DeviceConfig::bed()` | Builds a `Bed` from the configured dimensions. |
| `DeviceConfig::set_bed_size()` | Validates and applies positive, finite dimensions. |
| `DeviceConfig::header_lines()` / `footer_lines()` | Split the raw text into trimmed, non-empty lines for the compiler. |
| `DeviceConfig::to_json()` / `from_json()` | Serialise/parse the configuration as JSON. |
| `DeviceConfig::load_or_default()` / `save()` | Read/write the config file, falling back to defaults. |

The iced shell gained a two-tab sidebar:

* **Layout** — the existing document list, overlap and off-bed diagnostics.
* **Settings** — editable bed width/height and header/footer text fields, plus
  *Apply* and *Reset* buttons.

Applying a new bed size rebuilds the `Bed` used for rendering and placement;
documents keep their offsets so the operator can see what now falls off the bed.
Invalid bed dimensions are rejected with a status message and leave the applied
configuration untouched.

## Persistence

Device settings are cached between runs as JSON at:

```
$XDG_CONFIG_HOME/falcon-studio/device.json
# or, when XDG_CONFIG_HOME is unset:
$HOME/.config/falcon-studio/device.json
```

* Loaded once at startup via `DeviceConfig::load_or_default`; a missing or
  invalid file silently falls back to defaults.
* Written on every *Apply* and *Reset* via `DeviceConfig::save`, which creates
  parent directories as needed. Save failures are surfaced in the status line.

## Verification

* `cargo build -p falcon-studio` — clean.
* `cargo clippy --workspace --all-targets` — no warnings.
* `cargo test --workspace` — all tests pass (127 falcon-cam unit tests including
  10 new `DeviceConfig` tests covering validation, line splitting, JSON
  round-trip, and file save/load; 7 example-SVG, 2 scaffold, 7 CLI).

## Notes / follow-ups

* The header/footer are stored, validated and persisted but not yet fed into a
  GUI compile action; the CLI remains the compile path. Wiring them into
  `Compiler::with_gcode` is a small follow-up once a "Compile" button exists.
* Only device-level settings are persisted; the placed-document layout is not
  yet saved between sessions.
