# Hydra renderer kit

Operandi's bundled renderer kit for Hydra, OpenUSD's renderer interface.
Its helper, `operandi-hydra`, renders with **Storm** (OpenUSD's own fast
Hydra renderer) without a window: on the Mac through Metal, on Linux
(x86_64) through OpenGL in a headless EGL context (`src/gpu.cpp`); and with
any other Hydra render delegate whose plug-in is installed on its plugin
path (`usd-plugins/`): `operandi-hydra list` names them, with their
settings and outputs, and Operandi offers one Renderer entry each.

- `helper/`: the helper, C++ against OpenUSD from Blender's library pack.
  Apache-2.0 (`LICENSE`), a separate program from Operandi (GPL v3). It
  must never include code from `crates/operandi-usd/bridge`.
- `scripts/build-hydra-helper.sh` builds it and lays the kit out in
  `development/hydra/kit/hydra`; `scripts/test-hydra-helper.sh` is its
  smoke test. On Linux it needs `cmake`, a C++17 compiler and `patchelf`,
  and the kit carries its own `lib/` (libusd_ms and what it loads, from
  the pack).
- Running Operandi from a Linux checkout: there is no Linux app bundle
  yet, so point Operandi at the built kit with
  `OPERANDI_BUNDLED_KITS=development/hydra/kit` (the folder that holds
  `hydra/`), e.g. `OPERANDI_BUNDLED_KITS=$PWD/development/hydra/kit cargo
  run --profile qa -p operandi-app`.

```
operandi-hydra usd <file.usd> <out.exr|out.png> [--width W] [--height H] [--camera /Path]
operandi-hydra stats <image>
operandi-hydra list
operandi-hydra render <snapshot folder> <output folder>   (helper protocol 2)
```

The plan this follows is "Hydra in Operandi: plan v2" (steps H0 to H6).
