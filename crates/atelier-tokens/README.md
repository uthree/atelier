# atelier-tokens

UI-framework-independent design tokens for Atelier: theme directions (`Studio`, `Glass`, `Mono`),
appearances (`Light`, `Dark`), semantic and terminal ANSI palettes, WCAG contrast math, spacing,
radii, density (including `touch()`), type scales and motion durations — with zero dependencies.

## Install

```toml
[dependencies]
atelier-tokens = { git = "https://github.com/uthree/atelier", tag = "v0.4.0" }
```

Use it directly from mobile frontends (such as `gpui-mobile`), headless renderers, or tools that
do not share the desktop `gpui` ABI, while desktop apps continue to use `atelier` (which builds
its `Theme` directly from `atelier-tokens`).
