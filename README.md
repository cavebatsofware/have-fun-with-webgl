# WebGL Runner Game

A side-scrolling runner game built with Rust, WebAssembly, and WebGL. Jump over obstacles and see how long you can survive.

## What This Demonstrates

- Compiling Rust to WebAssembly with wasm-bindgen
- Calling WebGL APIs directly from Rust via web-sys
- Writing custom shaders (fragment shader for scrolling grid background, vertex shader for sprites)
- Game loop with requestAnimationFrame and delta time for frame-rate independence
- AABB collision detection
- RefCell/Rc pattern for shared mutable state in closures
- Handling keyboard events (using `event.key()` to respect OS keyboard layouts)
- Progressive difficulty (spawn rate and speed scale with score)

## Controls

- Space: Jump
- R: Restart (when game over)
- Any key: Continue after hit

## Building

```bash
wasm-pack build --target web
miniserve . --index index.html -p 8080
```

Open http://localhost:8080

## How It Works

You start with 3 lives. Obstacles scroll from right to left - jump over them to score points. Speed increases 5% every 10 points (caps at 1.5x). Spawn rate increases every 3 points.

Built with wasm-bindgen, web-sys, and pure WebGL (no game engines). Optimized with `opt-level = "z"` and LTO.
