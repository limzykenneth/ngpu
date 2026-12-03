# ngpu

[![pkg.pr.new](https://pkg.pr.new/badge/limzykenneth/ngpu)](https://pkg.pr.new/~/limzykenneth/ngpu)

An implementation of the WebGPU API for Node.js based on [wgpu](https://wgpu.rs/), [winit](https://github.com/rust-windowing/winit), and [NAPI-RS](https://napi.rs).

In addition to providing the WebGPU API, this package also provides a minimal canvas polyfill that runs a window using winit that wgpu and render into.

The aim is to implement all WebGPU interfaces where possible (API that relies on Web API may not be fully implemented or at all).

## Usage

The two main entry points for this project are `gpu` and `Canvas`

```ts
import { Canvas, gpu } from "ngpu";
```

where `gpu` can be used to polyfill `navigator` in the form of `const navigator = { gpu };` so the user have access to `navigator.gpu`. API for `gpu` follows the standard WebGPU implementation and won't be documented here.

While `Canvas` is a constructor that accept an optional configuration object.

```ts
const canvas = new Canvas({ width: 800, height: 600 });
```

Once created, the `canvas` object can be used similarly to a `HTMLCanvasElement`. Do note that not all APIs available to `HTMLCanvasElement` are implemented nor will they be necessarily implemented in the future.

Together the two entrypoints can be used to create a winit backed window with content drawn with wgpu.

```ts
import { Canvas, gpu } from "ngpu";

const navigator = { gpu };
const canvas = new Canvas({ width: 800, height: 600 });

const adapter = await navigator.gpu.requestAdapter();
const device = await adapter.requestDevice();

const presentationFormat = navigator.gpu.getPreferredCanvasFormat();

const context = canvas.getContext("webgpu");
context.configure({
  device,
  format: presentationFormat,
});

// Continue with WebGPU ....
```

The suggested pattern is to use dependency injection so that the same codebase can be reused for both web and Node.js (as long as the code does not use Web API code that is not supported by ngpu).

## Develop

To develop the project, you will need an up to date [Rust toolchain](https://rustup.rs/) and [Vite+](https://viteplus.dev/).

1. Install dependencies.
   ```sh
   vp i
   ```
2. Run build.
   ```sh
   vpr build
   ```
   This will build both the Rust and NAPI wrapper through NAPI-RS into `build/` and `vp pack` to add additional glue code and packaging into `dist/`. You should be using the output in `dist/` in your JS code.
3. Run examples with `vpx`.
   ```sh
   vpx examples/instanced-cube/main.ts
   ```

## Project status

This started out as a bit of a proof of concept and by working through the implementation, it turns out that it isn't too hard to implement the WebGPU API using wgpu (shouldn't really be a surprise though) with NAPI-RS.

Overall this should still be considered experimental and a work in progress. The internal implementation approach is not very consistent simply because I did this in multiple separate sessions and I sometimes change my approach halfway through without bothering to refactor everything else (I'll do this later, I promise). Some of the implementation feels a bit botched as well just to get things working so there likely will be areas for improvements.

The stretch goal of the project is to have something that can be used end-to-end for developing graphics programme in Node.js and part of that is for me to explore using it to enable running p5.js in Node.js using the same WebGPU code already done for p5.js' WebGPU mode.

## Prior art and sources I referenced

- [node-wgpu](https://github.com/bnoordhuis/node-wgpu) - An incomplete implementation from a few years ago that provided some initial approach ideas.
- [Learn Wgpu](https://sotrh.github.io/learn-wgpu/) - For initial proof of concept and some ideas around winit and ported examples.
- [WebGPU Learning Website](https://www.webgpu.net/en) - For ported examples.
- [WebGPU Samples](https://webgpu.github.io/webgpu-samples) - For ported examples.
