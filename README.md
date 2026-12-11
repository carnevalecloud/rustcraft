# RustCraft

An original first-person voxel sandbox written in Rust with Macroquad. No external art or proprietary Minecraft assets are required.

## Run

Install stable Rust, then:

```sh
cargo run --release
```

On Linux you may need your distribution's OpenGL/X11 development libraries. Run `cargo test` for world generation, meshing-independent ray traversal, and collision tests.

## Controls

- Click: capture the mouse (first click does not break a block)
- WASD: move
- Mouse: look
- Space: jump
- Left Shift: sprint
- Left click: break block
- Right click: place selected block
- 1–8 or mouse wheel: select material
- Escape: release mouse / pause
- R: respawn (while playing)

## Prototype

- Seeded, horizontally streamed terrain, 96 blocks high, with hills, mountains, forests, deserts, snow and underground caves
- 16 × 16 horizontal chunk sections, hidden-face elimination, batched mesh rendering
- First-person movement, gravity, AABB collision and voxel DDA picking
- Eight unlimited creative materials, crosshair, target outline and hotbar
- Incremental remeshing of changed chunks and their boundary neighbors

This is an initial desktop prototype, not yet a survival game. World edits survive chunk unloading and revisiting in the current session, but are not saved to disk. The loader streams one new chunk per frame, retains a four-chunk radius, and remeshes neighbors when chunks load or unload. Unloaded space blocks movement until terrain arrives. Next milestones: water and coastlines, original pixel-art texture atlas, persistence, mobile controls and browser build, crafting, inventory, lighting and creatures.
