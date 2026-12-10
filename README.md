# Frost Summon

A demo of a summon cinematic and its finishing move, made with the Exact game
engine (`game/` in the Exact checkout). The two characters are original. Python scripts in `tools/blender/` build them
in Blender and export them to `art/`.

```sh
bun exact.mjs mac --run     # build and open on this Mac
bun exact.mjs test-rust     # the hostless test of the whole show
bun exact.mjs test macos    # the menu, on the Mac host
```

Press Space or Enter (or the menu button) to summon. Press again for the
finishing move. **Again** restarts.

## Where things are

| File | What it holds |
|---|---|
| `logic/src/lib.rs` | The actors, and the show as a timeline. `summon(t)` and `overdrive(t)` return a `Look` (camera, poses, effects) for a time in seconds; `apply` writes it to the world. Each `if t < …` block is one camera shot. |
| `render/shaders/mirror.wgsl` | The mirror pass: the finished frame cut into shards, each showing the middle of the picture again. |
| `render/src/lib.rs` | The render hook that runs the mirror pass. It reads the `Mirror` resource (`amount`, `frost`, `spread`, `flash`). |
| `app.contract` | The battle menu and the damage number. |

Every animated value is a function of the scene's time, so the agent's clock can
go to any shot:

```sh
bun exact.mjs agent macos "tap go" "clock +20600" "screenshot mirror.png"
```

## The shots

Summon (30 s): in from the battle · arms wide · round the face · staff up ·
ice bursts up · she comes down the light · close on the fall · into the ice ·
**the mirror** (19–22 s) · the ice flies apart · the thrown cloak · the catch.

Finishing move (26.5 s): in from the battle · hand to her lips · arms wide ·
the spin · the sphere · the ring · the thrown light · the beast freezes ·
along the crest · **the snap** (20.3 s) · the ice breaks.

`proof.mjs` and `pins.json` are still the starter's. Replace the starter block
in `proof.mjs` before you run `bun exact.mjs prove`.
