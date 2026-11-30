# Hydra renderer kit

Operandi's bundled renderer kit for Hydra, OpenUSD's renderer interface.
Its helper, `operandi-hydra`, renders with **Storm** (OpenUSD's own fast
Hydra renderer) on the Mac, through Metal, without a window, and with
any other Hydra render delegate whose plug-in is installed on its plugin
path (`usd-plugins/`): `operandi-hydra list` names them, with their
settings and outputs, and Operandi offers one Renderer entry each.

- `helper/`: the helper, C++ against OpenUSD from Blender's library pack.
  Apache-2.0 (`LICENSE`), a separate program from Operandi (GPL v3). It
  must never include code from `crates/operandi-usd/bridge`.
- `scripts/build-hydra-helper.sh` builds it and lays the kit out in
  `development/hydra/kit/hydra`; `scripts/test-hydra-helper.sh` is its
  smoke test.

```
operandi-hydra usd <file.usd> <out.exr|out.png> [--width W] [--height H] [--camera /Path]
operandi-hydra stats <image>
operandi-hydra list
operandi-hydra render <snapshot folder> <output folder>   (helper protocol 2)
```

The plan this follows is "Hydra in Operandi: plan v2" (steps H0 to H6).
