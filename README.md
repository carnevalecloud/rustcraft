# RustCraft

An original first-person voxel sandbox written in Rust with Macroquad. No external art or proprietary Minecraft assets are required.

## Run

Install stable Rust, then:

```sh
cargo run --release
```

On Linux you may need your distribution's OpenGL/X11 development libraries. Run `cargo test` for world generation, meshing-independent ray traversal, and collision tests.

## Controls

- Select or create a world in the main menu
- WASD: move
- Mouse: look
- Space: jump / hold to swim upward
- Left Ctrl: swim downward
- Left Shift: sprint
- Left click: break block
- Right click: place selected block
- 1–8 or mouse wheel: select material
- Escape: toggle pause menu (resume, save now, save and return, FOV and mouse sensitivity)
- R: respawn (while playing)
- T: advance the in-game clock by three hours

## Prototype

- Seeded, horizontally streamed terrain, 96 blocks high, with hills, mountains, forests, deserts, snow and underground caves
- 16 × 16 horizontal chunk sections, hidden-face elimination, batched mesh rendering
- First-person movement, gravity, AABB collision and voxel DDA picking
- Eight unlimited creative materials, crosshair, target outline and hotbar
- Incremental remeshing of changed chunks and their boundary neighbors
- Original generated 16 × 16 pixel-art tiles with nearest filtering and atlas gutters
- Vertex ambient occlusion, directional face shading, distance fog, global day/night lighting, sun, moon and stars
- A 12-minute day/night cycle; time pauses with the game
- Sea-level oceans, inland basins, lowland river-like channels, sandy beaches and a dry spawn
- Separate alpha-blended water mesh pass, animated surface shading and underwater fog
- Water is non-solid; swimming, diving, and building into water are supported
- OpenGL terrain shader with a basic textured fallback if shader loading returns an error

## Worlds and saves

Create named worlds using numeric or text seeds, or leave the seed blank for a random seed. Load or delete worlds from the menu; deletion requires confirmation. Saves live under `worlds/` relative to the working directory. A versioned JSON file stores the seed, modified blocks, position, view direction, selected material, and time. The game autosaves every 15 seconds during play and saves on pause or explicit save-and-return. Close via the menu to avoid losing progress since the last autosave. Settings apply for the current app session. Saving uses a synced temporary file and rename; unsupported or damaged files cannot be loaded.

This is an initial desktop prototype, not yet a survival game. The loader streams one new chunk per frame, retains a four-chunk radius, and remeshes neighbors when chunks load or unload. Unloaded space blocks movement until terrain arrives. Water is static and does not refill after block placement; river channels are terrain contours, not a hydrological simulation. The terrain generation algorithm changed in 0.4. Next milestones: inventory and crafting, mobile controls and browser build, lighting and creatures.
