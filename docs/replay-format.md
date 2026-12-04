# Event Replay Script Format (`liuli-sim replay`)

Replay scripts are UTF-8 line-oriented text files parsed by `apps/settings-sim/src/replay.rs`. Comments starting with `#` and blank lines are ignored.

An optional header line may appear before the first timestamped event to select the application scenario (default when omitted: `settings` for backwards compatibility with v0.1 scripts):

```text
scenario terminal
```

Supported scenarios: `settings` (`SettingsApp`), `terminal` (`TerminalApp`).

Each subsequent non-empty line has the form:

```text
<time_ms> <op> [args...]
```

Timestamps (`u64` milliseconds) must be non-decreasing across lines. The simulator advances timers and dispatches input before presenting the frame and checking each pixel against `render_reference_fullscreen`. A key or pointer cancellation runs before timers at the same timestamp so that a detached input cannot fire an overdue hold. Any syntax error, decreasing timestamp, unknown op, wrong arg count, invalid shot name, or failed `expect` reports the 1-based line number, timestamp, and op and exits non-zero.

## Desktop input recordings (`liuli-trace 1`)

The desktop recorder (`host/sim/src/trace.rs`) writes `liuli-trace 1` files for `replay_trace`, starting with a `liuli-trace 1` header line and optional `# meta size=<W>x<H> profile=<profile>` comment. Timestamped lines (`<time_ms> <op>`) support:

- `tick`: advance engine timers and animations to `<time_ms>`
- `kind=<name>&v=<val>[&x=<x>&y=<y>[&dx=<dx>&dy=<dy>]]`: dispatch a raw input (`down`, `move`, `up`, `cancel`, `hover`, `wheel`, `next`, `prev`, `up_dir`, `down_dir`, `left`, `right`, `activate`, `adjust`, `back`, `cancel_all`, `key_down`, `key_up`, `key_cancel`, `profile`)
- `text <compose|commit|cancel|backspace|left|right> [utf8_hex]`: dispatch an IME/text-input event (`compose` / `commit` carry hex-encoded UTF-8)
- `composition <cancel-first|press-first> <pointer_id:u8> <x:i32> <y:i32>`: deliver a preedit cancellation and pointer press after one timer sample
- `focused_pressed <0|1>`: set single-button held press state on the focused control
- `resize <width:u32> <height:u32>`: resize the logical viewport
- `shot <name>`: capture a named checkpoint frame

A pointer press that also ends an IME preedit can deliver two operations after one timer sample. A single record preserves their order:

```text
42 composition cancel-first 1 -3 18
```

After the timestamp, `composition` takes the order, pointer ID (0–255), and signed 32-bit logical x and y coordinates. `cancel-first` delivers the preedit cancellation before pointer down. `press-first` delivers pointer down before the cancellation. When only one operation was delivered, the recorder writes the ordinary `text cancel` or `kind=down` record. Separate input records with equal timestamps each retain their own timer sample. The H743 and S3 panel fixture players report an unsupported IME operation for a composition press.

HTTP preview clients can save the `focus` and `text_generation` from `/state` when composition begins. Send them as `owner` and `generation` on each `/text` request and the pointer press that ends composition. A page, active modal root, or focused editor change expires the saved generation. A stale press still reaches its pointer target. Key-only clients bind their first preedit to the current generation until the composition ends.

## Supported Operations

| Op | Args | Effect |
|---|---|---|
| `next` | *(none)* | Dispatch `RawInput::Nav(NavDir::Next)` |
| `prev` | *(none)* | Dispatch `RawInput::Nav(NavDir::Prev)` |
| `nav_up` / `up_dir` | *(none)* | Dispatch `RawInput::Nav(NavDir::Up)` |
| `nav_down` / `down_dir` | *(none)* | Dispatch `RawInput::Nav(NavDir::Down)` |
| `nav_left` / `left` | *(none)* | Dispatch `RawInput::Nav(NavDir::Left)` |
| `nav_right` / `right` | *(none)* | Dispatch `RawInput::Nav(NavDir::Right)` |
| `nav` | `<next\|prev\|up\|down\|left\|right>` | Dispatch `RawInput::Nav(dir)` |
| `activate` | *(none)* | Dispatch `RawInput::Activate` |
| `adjust` | `<steps:i16>` | Dispatch `RawInput::Adjust(steps)` |
| `back` | *(none)* | Dispatch `RawInput::Back` |
| `key_down` | `<activate\|adjust_prev\|adjust_next>` | Dispatch `RawInput::KeyDown(hold_key)` |
| `key_up` | `<activate\|adjust_prev\|adjust_next>` | Dispatch `RawInput::KeyUp(hold_key)` |
| `cancel_all` | *(none)* | Cancel all held keys and contacts on host focus loss before advancing timers |
| `key_cancel` | `<activate\|adjust_prev\|adjust_next>` | Cancel a held key on focus loss and stop its repeat and press feedback |
| `down` | `<id:u8> <x:i32> <y:i32>` | Dispatch `RawInput::PointerDown` |
| `move` | `<id:u8> <x:i32> <y:i32>` | Dispatch `RawInput::PointerMove` |
| `up` | `<id:u8> <x:i32> <y:i32>` | Dispatch `RawInput::PointerUp` |
| `hover` | `<id:u8> <x:i32> <y:i32>` | Dispatch `RawInput::PointerHover` |
| `cancel` | `<id:u8>` | Dispatch `RawInput::PointerCancel` |
| `wheel` | `<x:i32> <y:i32> <dx:i32> <dy:i32>` | Dispatch `RawInput::PointerWheel` |
| `focused_pressed` | `<0\|1>` | Update single-button held press state on the focused control |
| `resize` | `<width:u32> <height:u32>` | Resize the simulated framebuffer |
| `profile` | `<token>` | Switch `InputProfile` at runtime |
| `text` | `<kind> [hex]` | Dispatch UTF-8 hex-encoded `TextInput` |
| `page` | `<dashboard\|settings\|diagnostics>` | Switch page via `TerminalMsg::SelectPage` (`terminal` scenario only) |
| `advance` | *(none)* | Advance timers, animations, and long-press repeat up to `time_ms` |
| `shot` | `<name>` | Validate `<name>` (`[A-Za-z0-9_-]`, unique in script), save `<out_dir>/<name>.(ppm\|png)` |
| `expect` | `<field> <value>` | Assert engine/model/focus/metrics/wakeup state (see below) |

## `shot` Filename Rules

- `<name>` must be a single non-empty filename segment composed strictly of `[A-Za-z0-9_-]`.
- Directory separators (`/`, `\`), drive colons (`:`), `.`, `..`, and duplicate shot names within the same script are rejected with a line-numbered error.

## `expect` Fields

- `page`: `dashboard`, `settings`, `diagnostics`
- `focus`: `brightness`, `sound`, `theme`, `monitor`, `reset`, `cancel`, `confirm`, `tab_dashboard`, `tab_settings`, `tab_diagnostics`, `dash_pause`, `dash_dec`, `dash_inc`, `bright_dec`, `bright_inc`, `diag_refresh`, `diag_monitor`, `none`, or raw key number
- `ring`: `true` / `false`
- `editing`: `true` / `false`
- `modal`: `open` / `closed`
- `toast`: exact toast string (e.g. `已恢复默认`, `诊断已刷新`) or `none`
- `capture`: `none`, `button`, `slider`, `candidate`, `scrolling`
- `scroll`: signed integer (`ScrollY` offset in px)
- `brightness`: integer (`0..=100`)
- `sound`: `on` / `off`
- `theme`: `light` / `dark`
- `monitoring`: `on` / `off`
- `temp`: Celsius value (`23.0`) or integer decidegrees (`230`)
- `load`: integer (`5..=100`)
- `samples`: Sparkline sample count (`0..=32`)
- `measured`: `measured_nodes` on last step
- `bands_le`: upper bound on bands transferred by last step
- `pixels_le`: upper bound on pixels transferred by last step
- `wakeup`: `now`, `on_event`, `at` (any `NextWakeup::At`), or `at:<ms>`

## CLI Usage

```powershell
python tools/build-ui.py --app apps/settings/Cargo.toml --firmware apps/settings-sim/Cargo.toml --action run --locked -- --bin liuli-sim -- replay apps/settings-sim/tests/fixtures/terminal.events --out target/liuli-v02-png --format png
python tools/build-ui.py --app apps/settings/Cargo.toml --firmware apps/settings-sim/Cargo.toml --action run --locked -- --bin liuli-sim -- preview --port 7878 --scenario terminal
python tools/build-ui.py --app apps/settings/Cargo.toml --firmware apps/settings-sim/Cargo.toml --action run --locked -- --bin liuli-sim -- window --scenario terminal --scale 2 --filter rgb
```
