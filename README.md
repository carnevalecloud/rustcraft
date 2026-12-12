# RustCraft

An original first-person voxel sandbox written in Rust with Macroquad. No external art or proprietary Minecraft assets are required.

## Run

Install stable Rust, then:

```sh
cargo run --release
```

On Linux you may need your distribution's OpenGL/X11 development libraries. Run `cargo test` for world generation, meshing-independent ray traversal, and collision tests.

## Experimental smooth terrain

New worlds can select Smooth (experimental, default) or Classic blocks. Smooth worlds (generator 9) keep the editable voxel grid but triangulate its continuous piecewise-linear density field using six tetrahedra per cell. Natural materials form continuous slopes and rounded cave walls; manufactured blocks, logs and foliage remain cubes. Mining and placement edit the same grid; ray picking samples the density field and movement uses sampled body collision plus slope stepping. Older worlds retain their original generator. Continuous fractional surface heights are cached per generated column, caves and edits retain signed occupancy samples, and distant terrain uses stitched, sloped triangle meshes. Current limitations: approximate sampled collision and target selection, block-sized excavation in survival, approximate distant forests and shorelines. This is not yet a full 7 Days to Die-style terrain engine.

Smooth terrain uses world-space triplanar atlas sampling with interpolated grass, dirt, stone, sand and snow weights. Steep slopes reveal dirt; distant materials gradually fade into average colors. Ore retains its own texture. Creative smooth worlds support a G-key excavation brush (single, radius 1, 2, 3); it removes natural terrain only and remeshes affected chunks once. Survival mining and classic worlds are unchanged.

## Graphics settings

Open Graphics from the world menu or pause screen. Low, Medium, High and Ultra presets set render distance, MSAA, shading, vertex ambient shading, atmospheric sky, cloud quality, water highlights and fog. High is the default (1280 blocks and 4× MSAA); Ultra extends to 2048 blocks and requests 8× MSAA. Individual controls create a custom preset. Save & back (or Escape) stores settings in `rustcraft-graphics.json` in the working directory. All settings except MSAA apply live; MSAA is allocated on startup. An environment override takes precedence if set. Basic shading avoids directional/exposure calculations in the final color; disabling ambient occlusion also disables baked vertex tint. Clouds require the atmospheric sky. Water effects are approximate highlights, not scene reflections.

## Anti-aliasing

4× multisample anti-aliasing (MSAA) is requested by the default High preset. Pixel-art textures retain nearest-neighbor filtering. To choose a different sample count, restart with the environment variable `RUSTCRAFT_MSAA` set to 1 (off), 2, 4 or 8. Invalid environment overrides use the saved setting. Actual support depends on the graphics driver and platform.

Linux/macOS:
```sh
RUSTCRAFT_MSAA=8 cargo run --release
```

Windows PowerShell:
```powershell
$env:RUSTCRAFT_MSAA="8"
cargo run --release
```

## Controls

- Select or create a world in the main menu
- WASD: move
- Mouse: look
- Space: jump / hold to swim upward
- Left Ctrl: swim downward
- Left Shift: sprint
- Left click: break block (hold in survival)
- E: inventory and hand crafting in survival
- F: eat selected food in survival
- Left click a creature to attack
- Right click a crafting table, or open inventory within four blocks, for table recipes
- Right click: place selected block
- 1–8 or mouse wheel: select material
- Escape: toggle pause menu (resume, save now, save and return, FOV, mouse sensitivity and graphics settings)
- G: cycle excavation brush radius (smooth creative worlds only)
- R: respawn (creative only)
- T: advance the in-game clock by three hours (creative only)

## Prototype

- Seeded, horizontally streamed terrain, 96 blocks high, with hills, mountains, forests, deserts, snow and underground caves
- 16 × 16 horizontal chunk sections, hidden-face elimination, batched mesh rendering
- First-person movement, gravity, AABB collision and voxel DDA picking
- Eight unlimited creative materials, crosshair, target outline and hotbar
- Incremental remeshing of changed chunks and their boundary neighbors
- Original generated 16 × 16 pixel-art tiles with nearest filtering and atlas gutters
- Stronger vertex ambient occlusion, animated directional sun and moon shading, warm sunsets, cool ambient light, distance fog and stars
- Baked local skylight exposure from roofs and leaf canopies, updated when chunks or nearby blocks change; dark caves and brighter open terrain
- Water Fresnel-style grazing-angle reflections and animated sun highlights (no screen-space reflections)
- Lighting is a local exposure approximation, not a propagated voxel light field or dynamic cast-shadow map
- A 12-minute day/night cycle with a gradient sky, softly glowing sun, moon, procedural stars and moving layered voxel-style clouds; time and cloud motion pause with the game
- Sky is rendered in a separate depth-free shader before terrain; sky colors blend into the distant fog. Clouds are procedural visual layers, not physical world blocks, and a simple celestial fallback is available if the sky shader cannot load.
- Sea-level oceans, inland basins, lowland river-like channels, sandy beaches and a dry spawn
- Separate alpha-blended water mesh pass, animated surface shading and underwater fog
- Water is non-solid; swimming, diving, and building into water are supported
- OpenGL terrain shader with a basic textured fallback if shader loading returns an error

## Worlds and saves

Create named worlds using numeric or text seeds, or leave the seed blank for a random seed. Load or delete worlds from the menu; deletion requires confirmation. Saves live under `worlds/` relative to the working directory. A versioned JSON file stores the seed, modified blocks, position, view direction, selected material, and time. The game autosaves every 15 seconds during play and saves on pause or explicit save-and-return. Close via the menu to avoid losing progress since the last autosave. Graphics settings persist across app sessions; FOV and mouse sensitivity apply for the current session. Saving uses a synced temporary file and rename; unsupported or damaged files cannot be loaded.

## Survival prototype

Choose Creative or Survival at world creation. Survival has 32 inventory slots (first eight are the hotbar), stack limits, direct resource collection, finite building materials, hand crafting and crafting tables. Craft wooden/stone pickaxes, axes and shovels. Tools have durability; ores require appropriate pickaxes. New worlds contain coal, iron, gold and diamond ore. Older worlds keep their original generator and creative mode; inventory and mode persist in version 2 saves. Survival now includes health, hunger, oxygen, fall damage, drowning, regeneration, death and respawn (inventory retained). Grazers spawn and wander; hostile stalkers chase at night and disappear at daylight. Kill grazers for raw meat. Craft a furnace from stone and use nearby furnace recipes with coal to cook food or smelt raw iron/gold. Smelting is immediate rather than timed. Iron and diamond pickaxes and four sword tiers are available; gold and diamond ore require iron or diamond picks. Vitals persist; creatures are session-local. Physical dropped-item entities and advanced mob pathfinding are future work. The loader streams one new chunk per frame, loads a four-chunk full-detail radius and retains a five-chunk radius, and remeshes neighbors when chunks load or unload. Unloaded space blocks movement until terrain arrives. Water is static and does not refill after block placement; river channels are terrain contours, not a hydrological simulation. The terrain generation algorithm changed in 0.4. Distant terrain uses inexpensive four-block heightfield samples, with a default 80-chunk (1280-block) fog horizon and adjustable 8–128 chunk (128–2048 block) view range. Far terrain approximates the generated surface and includes simplified, deterministically placed tree silhouettes; edits and caves appear only when full chunks load. Generator version 8 gives newly created worlds oak, birch-shaped and pine trees with variable height, branched trunks, irregular canopies and clustered forest density. Older saves preserve their original tree generator; all versions gain distant tree proxies and refreshed bark/leaf textures. Tree types currently share the existing log and leaf items. Extreme-distance forests are thinned to reduce rendering cost. The horizon groups distant meshes into 8×8-chunk regions to reduce draw calls, with eight-block samples in the far interior and matching four-block samples at region borders. The near cache streams 32 tiles and the far cache four regions per frame. Exposed water sits 0.08 blocks below the solid block top, uses strict depth testing and writes depth, and omits concealed, underside and unloaded-edge faces. Underwater visibility remains short. Next milestones: mobile controls and browser build, deeper creature AI and timed furnaces.
